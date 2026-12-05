//! The user's own wallpapers, one for each display, which win over the theme's: a picture the
//! user picks, or the ones a Cocoon data folder keeps in `wallpapers/` (`main.png` for the primary
//! display, `external.<ext>` for the other, as Cocoon names them).
//!
//! Each is copied to `<data>/user/wallpapers/<main|external>.<ext>`, so it survives the source
//! file going away and travels with a backup of the `user` folder.

use std::fs;
use std::path::{Path, PathBuf};

use zl_config::theme::USER_ART_DIR_NAME;
use zl_theme::WALLPAPER_EXTENSIONS;

use crate::error::CoreError;
use crate::Service;

/// The display a wallpaper is for, in Cocoon's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WallpaperDisplay {
    /// Android's primary display (on the AYN Thor the large top screen).
    Main,
    /// The other display.
    External,
}

impl WallpaperDisplay {
    /// Both displays, main first.
    pub const ALL: [WallpaperDisplay; 2] = [WallpaperDisplay::Main, WallpaperDisplay::External];

    /// The file stem, the same in our folder and in Cocoon's.
    fn stem(self) -> &'static str {
        match self {
            WallpaperDisplay::Main => "main",
            WallpaperDisplay::External => "external",
        }
    }
}

/// `<dir>/<stem>.<ext>` with a wallpaper extension, any case; the first one found.
fn find_by_stem(dir: &Path, stem: &str) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.rsplit_once('.').is_some_and(|(s, ext)| {
                s.eq_ignore_ascii_case(stem)
                    && WALLPAPER_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
            })
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The folder of the user's wallpapers inside the data folder.
fn user_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(USER_ART_DIR_NAME).join("wallpapers")
}

/// The user's wallpaper for `display`, if one was set.
pub(crate) fn user_wallpaper(data_dir: &Path, display: WallpaperDisplay) -> Option<PathBuf> {
    find_by_stem(&user_dir(data_dir), display.stem())
}

/// Replaces the user's wallpaper of `display` with a copy of `source`, or removes it with `None`.
/// A file without a wallpaper extension is `InvalidInput`; one that cannot be read is `NotFound`.
fn store(
    data_dir: &Path,
    display: WallpaperDisplay,
    source: Option<&Path>,
) -> Result<(), CoreError> {
    let ext = match source {
        Some(path) => Some(
            path.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .filter(|e| WALLPAPER_EXTENSIONS.contains(&e.as_str()))
                .ok_or(CoreError::InvalidInput)?,
        ),
        None => None,
    };
    let dir = user_dir(data_dir);
    while let Some(old) = find_by_stem(&dir, display.stem()) {
        fs::remove_file(old).map_err(|_| CoreError::Database)?;
    }
    if let (Some(path), Some(ext)) = (source, ext) {
        fs::create_dir_all(&dir).map_err(|_| CoreError::Database)?;
        fs::copy(path, dir.join(format!("{}.{ext}", display.stem())))
            .map_err(|_| CoreError::NotFound)?;
    }
    Ok(())
}

impl Service {
    /// Sets the user's wallpaper of `display` to a copy of the file at `source`, or with `None`
    /// goes back to the theme's. `InvalidInput` for a file that is not a wallpaper (by its
    /// extension: png, webp, gif, mp4, webm, jpg), `NotFound` when it cannot be read.
    pub fn set_user_wallpaper(
        &self,
        display: WallpaperDisplay,
        source: Option<&str>,
    ) -> Result<(), CoreError> {
        store(&self.data_dir, display, source.map(Path::new))?;
        self.invalidate_theme();
        Ok(())
    }

    /// Whether the user set a wallpaper of their own for `display`.
    pub fn has_user_wallpaper(&self, display: WallpaperDisplay) -> bool {
        user_wallpaper(&self.data_dir, display).is_some()
    }

    /// Copies the wallpapers a Cocoon data folder keeps (`wallpapers/main.*`, `external.*`) as the
    /// user's own; a display Cocoon has none for keeps what it had. Returns how many were copied.
    pub(crate) fn import_cocoon_wallpapers(&self, cocoon_dir: &Path) -> u32 {
        let dir = cocoon_dir.join("wallpapers");
        let mut copied = 0;
        for display in WallpaperDisplay::ALL {
            if let Some(found) = find_by_stem(&dir, display.stem()) {
                if store(&self.data_dir, display, Some(&found)).is_ok() {
                    copied += 1;
                }
            }
        }
        if copied > 0 {
            self.invalidate_theme();
        }
        copied
    }
}
