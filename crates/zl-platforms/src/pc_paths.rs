//! The Windows path of a game exe from its Android path and the drives of a PC client
//! (`pc_import.drives`): computed when needed, never stored.

use zl_config::pc_games::ANDROID_PATH_ALIASES;

use crate::model::{PcDrive, PcImport};

/// The segments of an absolute Android path, with the aliases of the primary storage replaced by
/// their canonical form and empty segments dropped. `None` for a relative path or one with a `.`
/// or `..` segment.
fn canonical_segments(path: &str) -> Option<Vec<String>> {
    let path = path.trim();
    if !path.starts_with('/') {
        return None;
    }
    let mut full = path.to_string();
    for (alias, canonical) in ANDROID_PATH_ALIASES {
        if path == *alias || path.starts_with(&format!("{alias}/")) {
            full = format!("{canonical}{}", &path[alias.len()..]);
            break;
        }
    }
    let parts: Vec<&str> = full.split('/').filter(|s| !s.is_empty()).collect();
    if parts.iter().any(|s| *s == "." || *s == "..") {
        return None;
    }
    Some(parts.into_iter().map(str::to_string).collect())
}

impl PcImport {
    /// The Windows path (`D:\Games\Foo\foo.exe`) of `android_path`, through the drive whose root
    /// is the longest one that contains it. `None` when no drive contains it, when the path is
    /// not absolute or has `.`/`..` segments, or when a segment has a backslash (it would read
    /// as a separator).
    pub fn windows_path(&self, android_path: &str) -> Option<String> {
        let target = canonical_segments(android_path)?;
        let best = self
            .drives
            .iter()
            .filter_map(|d: &PcDrive| Some((d, canonical_segments(&d.root)?)))
            .filter(|(_, root)| target.starts_with(root))
            .max_by_key(|(_, root)| root.len())?;
        let rest = &target[best.1.len()..];
        if rest.iter().any(|s| s.contains('\\')) {
            return None;
        }
        Some(format!("{}:\\{}", best.0.letter, rest.join("\\")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default drives of WinNative: `D:` the public Download folder, `F:` the storage root.
    fn drives() -> PcImport {
        PcImport {
            strategy: crate::PcStrategy::BootExe,
            profile: None,
            drives: vec![
                PcDrive {
                    letter: "D".into(),
                    root: "/storage/emulated/0/Download".into(),
                },
                PcDrive {
                    letter: "F".into(),
                    root: "/storage/emulated/0".into(),
                },
            ],
            default_storage: None,
            steam_library: None,
        }
    }

    /// The longest root wins, spaces and nesting are kept, the root itself is `X:\`.
    #[test]
    fn the_longest_drive_wins() {
        let d = drives();
        let cases = [
            (
                "/storage/emulated/0/Download/My Games/Foo Bar/bin/foo.exe",
                Some("D:\\My Games\\Foo Bar\\bin\\foo.exe"),
            ),
            (
                "/storage/emulated/0/Games/foo.exe",
                Some("F:\\Games\\foo.exe"),
            ),
            ("/storage/emulated/0/Download", Some("D:\\")),
            ("/storage/emulated/0/Download/", Some("D:\\")),
            (
                "/storage/emulated/0/Downloads/foo.exe",
                Some("F:\\Downloads\\foo.exe"),
            ),
            ("/sdcard/Download/g/a.exe", Some("D:\\g\\a.exe")),
            ("/storage/ABCD-1234/Games/a.exe", None),
            ("Download/a.exe", None),
            ("/storage/emulated/0/Download/../x.exe", None),
            ("/storage/emulated/0/Download/a\\b.exe", None),
        ];
        for (android, want) in cases {
            assert_eq!(d.windows_path(android).as_deref(), want, "{android}");
        }
    }

    /// Without drives nothing maps.
    #[test]
    fn no_drives_no_path() {
        let mut d = drives();
        d.drives.clear();
        assert_eq!(d.windows_path("/storage/emulated/0/a.exe"), None);
    }
}
