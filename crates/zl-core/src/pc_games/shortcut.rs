//! The `.desktop` shortcut of the `desktop_shortcut` strategy (Winlator): a small text file the
//! client reads from any path it is given. It names the exe by its Windows path and the container
//! it runs in.

use std::fs;
use std::path::{Path, PathBuf};

use zl_config::pc_games::{SHORTCUTS_SUBDIR, SHORTCUT_BACKSLASHES, SHORTCUT_EXTENSION};
use zl_platforms::PcImport;

use super::PcError;
use crate::app_games::free_path;

/// `text` on one line: line breaks and other control characters become spaces.
fn one_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    flat.trim().to_string()
}

/// The content of the shortcut for the exe at `win_path` (`D:\Games\Foo\foo.exe`): name, the
/// `wine` command and the container. The client unescapes the command line twice, so every
/// backslash of the path is written as `SHORTCUT_BACKSLASHES`; the path comes after the last
/// `wine ` of the line and is not quoted.
pub(crate) fn desktop_entry(title: &str, win_path: &str, container: i64) -> String {
    let exec_path = win_path.replace('\\', &"\\".repeat(SHORTCUT_BACKSLASHES));
    let exe_file = win_path.rsplit('\\').next().unwrap_or(win_path);
    format!(
        "[Desktop Entry]\nName={}\nExec=wine {exec_path}\nType=Application\n\
         StartupNotify=true\nIcon=\nStartupWMClass={exe_file}\n\n\
         [Extra Data]\ncontainer_id={container}\n",
        one_line(title)
    )
}

/// The folder of the shortcuts: `SHORTCUTS_SUBDIR` under the Android root of the client's first
/// drive (its public Download folder).
fn shortcuts_dir(import: &PcImport) -> Option<PathBuf> {
    let drive = import.drives.first()?;
    Some(Path::new(&drive.root).join(SHORTCUTS_SUBDIR))
}

/// Writes the shortcut `<stem>.desktop` for the exe at `win_path` and returns its Android path.
/// A shortcut with the same content is reused, a different one under the same name is kept and
/// the new one gets `(2)`. `StorageUnreachable` when the folder cannot be created or written.
pub(crate) fn write_shortcut(
    import: &PcImport,
    stem: &str,
    title: &str,
    win_path: &str,
    container: i64,
) -> Result<PathBuf, PcError> {
    let dir = shortcuts_dir(import).ok_or(PcError::ClientUnsupported)?;
    fs::create_dir_all(&dir).map_err(|_| PcError::StorageUnreachable)?;
    let text = desktop_entry(title, win_path, container);
    let path = free_path(&dir, stem, SHORTCUT_EXTENSION, &text);
    fs::write(&path, text).map_err(|_| PcError::StorageUnreachable)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Exec line carries four backslashes for each one of the path, the drive colon included;
    /// the name is one line.
    #[test]
    fn the_exec_line_escapes_every_backslash_four_times() {
        let text = desktop_entry("Foo\nBar", r"D:\My Games\Foo\foo.exe", 3);
        assert_eq!(
            text,
            "[Desktop Entry]\nName=Foo Bar\n\
             Exec=wine D:\\\\\\\\My Games\\\\\\\\Foo\\\\\\\\foo.exe\n\
             Type=Application\nStartupNotify=true\nIcon=\nStartupWMClass=foo.exe\n\n\
             [Extra Data]\ncontainer_id=3\n"
        );
    }
}
