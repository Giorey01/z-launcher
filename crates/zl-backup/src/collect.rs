//! Which files of the app data folder go into a backup: the essential folders and the optional
//! groups the user chose. Symbolic links are never followed or stored.

use std::fs;
use std::path::{Path, PathBuf};

use zl_config::backup as cfg;

use crate::error::BackupError;
use crate::manifest::{Group, FILES_PREFIX};

/// A file to put in the archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// Where it is on disk.
    pub disk: PathBuf,
    /// Its path inside the ZIP (`files/...`).
    pub entry: String,
    /// Its size in bytes.
    pub size: u64,
}

/// Every file under the essential folders and the folders of `groups`, in path order.
pub fn collect(data_dir: &Path, groups: &[Group]) -> Result<Vec<Source>, BackupError> {
    let mut dirs: Vec<&str> = cfg::ESSENTIAL_DIRS.to_vec();
    dirs.extend(groups.iter().map(|g| g.dir()));
    let mut found = Vec::new();
    for dir in dirs {
        walk(
            &data_dir.join(dir),
            &format!("{FILES_PREFIX}{dir}"),
            &mut found,
        )?;
    }
    found.sort_by(|a, b| a.entry.cmp(&b.entry));
    Ok(found)
}

/// Adds the regular files below `dir` (named `entry` in the ZIP) to `out`.
fn walk(dir: &Path, entry: &str, out: &mut Vec<Source>) -> Result<(), BackupError> {
    let Ok(read) = fs::read_dir(dir) else {
        return Ok(());
    };
    for item in read {
        let item = item?;
        let Some(name) = item.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let meta = fs::symlink_metadata(item.path())?;
        let child = format!("{entry}/{name}");
        if meta.is_dir() {
            walk(&item.path(), &child, out)?;
        } else if meta.is_file() {
            out.push(Source {
                disk: item.path(),
                entry: child,
                size: meta.len(),
            });
        }
    }
    Ok(())
}
