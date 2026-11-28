//! Moving the stored paths to the storage of this device (`docs/spec/backup.md` §5): the data
//! folder moves to the current one, the internal storage to the current internal storage, and a
//! removable volume to the only removable volume left when there is no doubt which one it is.
//! What cannot be placed is left as it is and named in the report.

use crate::manifest::Manifest;

/// What happens to a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mapped {
    /// Stays as it is.
    Unchanged,
    /// Becomes this path.
    To(String),
    /// Lies under this root of the backup, which has no counterpart here.
    Unmapped(String),
}

/// The prefix rules of one restore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remapper {
    /// `(from, to)` prefixes.
    rules: Vec<(String, String)>,
    /// Roots of the backup with no counterpart on this device.
    unmapped: Vec<String>,
}

/// True for the roots that are the device's own internal storage, whatever their spelling.
fn is_primary(root: &str) -> bool {
    root == "/sdcard" || root == "/storage/self/primary" || root.starts_with("/storage/emulated/")
}

/// True when `path` is `root` or lies below it.
fn is_under(path: &str, root: &str) -> bool {
    path.strip_prefix(root)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl Remapper {
    /// The rules to bring a backup made by `old` onto a device whose data folder is `data_dir`
    /// and whose storage roots are `roots`.
    pub fn new(old: &Manifest, data_dir: &str, roots: &[String]) -> Remapper {
        let mut remapper = Remapper {
            rules: Vec::new(),
            unmapped: Vec::new(),
        };
        if !old.data_dir.is_empty() && old.data_dir != data_dir {
            remapper
                .rules
                .push((old.data_dir.clone(), data_dir.to_string()));
        }
        let gone: Vec<&String> = old
            .storage_roots
            .iter()
            .filter(|r| !roots.contains(r))
            .collect();
        let new: Vec<&String> = roots
            .iter()
            .filter(|r| !old.storage_roots.contains(r))
            .collect();
        let new_primary = new.iter().find(|r| is_primary(r));
        let new_removable: Vec<&&String> = new.iter().filter(|r| !is_primary(r)).collect();
        let gone_removable = gone.iter().filter(|r| !is_primary(r)).count();
        for root in gone {
            let target = if is_primary(root) {
                new_primary
            } else if gone_removable == 1 && new_removable.len() == 1 {
                new_removable.first().copied()
            } else {
                None
            };
            match target {
                Some(to) => remapper.rules.push((root.clone(), (*to).clone())),
                None => remapper.unmapped.push(root.clone()),
            }
        }
        remapper
    }

    /// What happens to `path`: the longest root it lies under decides.
    pub fn map(&self, path: &str) -> Mapped {
        let rule = self
            .rules
            .iter()
            .filter(|(from, _)| is_under(path, from))
            .max_by_key(|(from, _)| from.len());
        let lost = self
            .unmapped
            .iter()
            .filter(|root| is_under(path, root))
            .max_by_key(|root| root.len());
        match (rule, lost) {
            (Some((from, _)), Some(root)) if root.len() > from.len() => {
                Mapped::Unmapped(root.clone())
            }
            (Some((from, to)), _) => Mapped::To(format!("{to}{}", &path[from.len()..])),
            (None, Some(root)) => Mapped::Unmapped(root.clone()),
            (None, None) => Mapped::Unchanged,
        }
    }
}
