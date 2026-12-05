//! Which Smart Folders the Home shows: each one (Favourites, Recent, Most played, New, Never
//! played, Apps, Emulators, Hidden) can be switched off by the user. A folder switched off only
//! leaves the Home: its games, and the folder itself when opened by id, stay as they are.

use crate::error::CoreError;
use crate::smart_folders::{id_of, theme_type_of};
use crate::types::{FolderKind, PlatformEntry};
use crate::Service;

/// Start of the setting key that hides a Smart Folder from the Home, followed by its type.
const KEY_HIDE_PREFIX: &str = "home.hide.";
/// Stored value of a folder switched off.
const HIDDEN: &str = "1";
/// Stored value of a folder switched back on.
const SHOWN: &str = "0";

/// The Smart Folders the user can switch on and off, in Home order.
pub fn home_folder_kinds() -> Vec<FolderKind> {
    vec![
        FolderKind::Favorites,
        FolderKind::Recent,
        FolderKind::MostPlayed,
        FolderKind::New,
        FolderKind::NeverPlayed,
        FolderKind::Apps,
        FolderKind::Emulators,
        FolderKind::Hidden,
    ]
}

/// The setting key of a Smart Folder kind; `None` for a platform or a manual folder.
fn key_of(kind: FolderKind) -> Option<String> {
    theme_type_of(id_of(kind)).map(|t| format!("{KEY_HIDE_PREFIX}{t}"))
}

impl Service {
    /// Whether the Home shows the folder of `kind`; platforms and manual folders always show.
    pub fn home_folder_shown(&self, kind: FolderKind) -> Result<bool, CoreError> {
        let Some(key) = key_of(kind) else {
            return Ok(true);
        };
        Ok(self.db().setting(&key)?.as_deref() != Some(HIDDEN))
    }

    /// Shows or hides the Smart Folder of `kind` on the Home; `InvalidInput` for a platform or a
    /// manual folder, which cannot be switched off.
    pub fn set_home_folder_shown(&self, kind: FolderKind, shown: bool) -> Result<(), CoreError> {
        let key = key_of(kind).ok_or(CoreError::InvalidInput)?;
        let value = if shown { SHOWN } else { HIDDEN };
        Ok(self.db().set_setting(&key, value)?)
    }

    /// `entries` without the Smart Folders the user switched off.
    pub(crate) fn only_shown(
        &self,
        entries: Vec<PlatformEntry>,
    ) -> Result<Vec<PlatformEntry>, CoreError> {
        let mut out = Vec::with_capacity(entries.len());
        for entry in entries {
            if self.home_folder_shown(entry.kind)? {
                out.push(entry);
            }
        }
        Ok(out)
    }
}
