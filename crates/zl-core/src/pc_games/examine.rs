//! Examination of a game folder: which executables it holds, which of them can be the game, and
//! how the game should be called.

use std::fs;
use std::path::{Path, PathBuf};

use zl_config::pc_games::{EXE_EXTENSION, NON_GAME_EXE_PREFIXES};
use zl_media::display_title;

use super::pe::{read_pe_info, PeInfo};
use super::PcError;

/// An executable of a game folder that is a real Windows image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcExecutable {
    /// Absolute path.
    pub path: PathBuf,
    /// Path relative to the game folder, with `/` separators.
    pub relative: String,
    /// What its header says.
    pub pe: PeInfo,
}

/// What a folder holds, ready to pick the game from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderExam {
    /// The title: the folder's name, cleaned like a ROM's.
    pub title: String,
    /// The executables that can be the game (installers dropped, headers valid), root first and
    /// then the sub-folders, each part by name.
    pub executables: Vec<PcExecutable>,
}

/// Whether `file_name` is an `.exe` (any case).
fn is_exe(file_name: &str) -> bool {
    Path::new(file_name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXE_EXTENSION))
}

/// Whether the exe called `file_name` is an installer, an uninstaller or a similar helper.
pub(crate) fn is_non_game_exe(file_name: &str) -> bool {
    let stem = file_name.to_lowercase();
    let stem = stem.strip_suffix(".exe").unwrap_or(&stem);
    NON_GAME_EXE_PREFIXES.iter().any(|p| stem.starts_with(p))
}

/// The `.exe` files directly inside `dir`, sorted by name; unreadable folders give none.
fn exes_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| is_exe(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    found.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    found
}

/// The immediate sub-folders of `dir`, sorted by name.
fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    found.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    found
}

/// The name of a game folder as a title: its last component, cleaned.
pub fn title_of_folder(folder: &Path) -> String {
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    display_title(&name)
}

/// The executable at `path` as a candidate, relative to `folder`; `None` when its header is not
/// a PE image.
pub(crate) fn executable_at(folder: &Path, path: &Path) -> Option<PcExecutable> {
    let pe = read_pe_info(path)?;
    let relative = path
        .strip_prefix(folder)
        .ok()?
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    Some(PcExecutable {
        path: path.to_path_buf(),
        relative,
        pe,
    })
}

/// Looks at `folder`: the `.exe` files in its root and in its immediate sub-folders, minus the
/// installers and the files that are not Windows images. `NoExecutable` when no exe is left
/// after the installers go, `NotPe` when exes are left but none has a valid header.
pub fn examine_folder(folder: &Path) -> Result<FolderExam, PcError> {
    let mut dirs = vec![folder.to_path_buf()];
    dirs.extend(subfolders(folder));
    let named: Vec<PathBuf> = dirs
        .iter()
        .flat_map(|d| exes_in(d))
        .filter(|p| !is_non_game_exe(&p.file_name().unwrap_or_default().to_string_lossy()))
        .collect();
    if named.is_empty() {
        return Err(PcError::NoExecutable);
    }
    let executables: Vec<PcExecutable> = named
        .iter()
        .filter_map(|p| executable_at(folder, p))
        .collect();
    if executables.is_empty() {
        return Err(PcError::NotPe);
    }
    Ok(FolderExam {
        title: title_of_folder(folder),
        executables,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Installers, uninstallers and helpers are dropped whatever their case; games are not.
    #[test]
    fn installer_names_are_recognised() {
        for name in [
            "setup.exe",
            "Setup_Game.EXE",
            "unins000.exe",
            "vc_redist.x64.exe",
            "DXSETUP.exe",
            "UnityCrashHandler64.exe",
        ] {
            assert!(is_non_game_exe(name), "{name}");
        }
        for name in [
            "Game.exe",
            "settings.exe",
            "Hades.exe",
            "run_setup_later.exe",
        ] {
            assert!(!is_non_game_exe(name), "{name}");
        }
    }

    /// The title is the folder's name without the tags a release name carries.
    #[test]
    fn the_title_is_the_cleaned_folder_name() {
        assert_eq!(
            title_of_folder(Path::new("/games/Super_Meat_Boy")),
            "Super Meat Boy"
        );
        assert_eq!(
            title_of_folder(Path::new("/games/Hollow Knight (v1.5)")),
            "Hollow Knight"
        );
    }
}
