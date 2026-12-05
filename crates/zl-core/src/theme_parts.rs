//! The three images of the smart folders (icon, logo, hero) chosen one by one: each can come
//! from a different installed smart folder pack, the way the theme page offers them, while the
//! others keep following the theme (`docs/spec/cocoon-theme.md` §8).
//!
//! A part's pack is stored under its own setting key and comes before every other pack in the
//! precedence (only the user's own art wins over it). The older single choice for the whole
//! smart folders layer still works: choosing one part copies it into the three parts first, so
//! "from the theme" on one part really goes back to the theme for that part only.

use std::collections::BTreeMap;
use std::path::PathBuf;

use zl_theme::{list_installed, AssetCategory};

use crate::error::CoreError;
use crate::theme_files::pack_key;
use crate::Service;

/// One of the images of a smart folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmartFolderPart {
    /// The tile's icon.
    Icon,
    /// The logo over the hero.
    Logo,
    /// The large picture of the top screen.
    Hero,
}

impl SmartFolderPart {
    /// The three parts, in the order the theme page lists them.
    pub const ALL: [SmartFolderPart; 3] = [
        SmartFolderPart::Icon,
        SmartFolderPart::Logo,
        SmartFolderPart::Hero,
    ];

    /// The name of the part in slot keys and setting keys (`icon`, `logo`, `hero`).
    pub fn as_str(self) -> &'static str {
        match self {
            SmartFolderPart::Icon => "icon",
            SmartFolderPart::Logo => "logo",
            SmartFolderPart::Hero => "hero",
        }
    }
}

/// The chosen pack of one part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartChoice {
    /// The part.
    pub part: SmartFolderPart,
    /// The pack chosen for it; `None` when it follows the theme.
    pub pack_id: Option<String>,
}

/// Setting key of the pack of `part`.
pub(crate) fn part_key(part: SmartFolderPart) -> String {
    format!(
        "{}.{}",
        pack_key(AssetCategory::SmartFolders),
        part.as_str()
    )
}

/// The slots of `files` that are the image `part` of a smart folder (by type or by platform).
pub(crate) fn part_slots(
    files: BTreeMap<String, PathBuf>,
    part: SmartFolderPart,
) -> BTreeMap<String, PathBuf> {
    let tail = format!("/{}", part.as_str());
    files
        .into_iter()
        .filter(|(slot, _)| slot.starts_with("smart_folder") && slot.ends_with(&tail))
        .collect()
}

impl Service {
    /// The pack each part of the smart folders uses, explicit choices only (a part without one
    /// follows the theme, or the older whole-layer choice when that is set).
    pub fn smart_folder_parts(&self) -> Vec<PartChoice> {
        let whole = self.theme_setting(&pack_key(AssetCategory::SmartFolders));
        SmartFolderPart::ALL
            .iter()
            .map(|&part| PartChoice {
                part,
                pack_id: self
                    .theme_setting(&part_key(part))
                    .or_else(|| whole.clone()),
            })
            .collect()
    }

    /// Chooses the smart folder pack of one part, or with `None` lets it follow the theme. An id
    /// that is not an installed smart folder pack is `NotFound`.
    pub fn set_smart_folder_pack(
        &self,
        part: SmartFolderPart,
        pack_id: Option<&str>,
    ) -> Result<(), CoreError> {
        if let Some(id) = pack_id {
            let installed = list_installed(&self.data_dir);
            let known = installed
                .packs
                .iter()
                .any(|p| p.category == AssetCategory::SmartFolders && p.id == id);
            if !known {
                return Err(CoreError::NotFound);
            }
        }
        let db = self.db();
        let whole_key = pack_key(AssetCategory::SmartFolders);
        if let Some(whole) = db.setting(&whole_key)?.filter(|w| !w.is_empty()) {
            for other in SmartFolderPart::ALL {
                if db.setting(&part_key(other))?.is_none_or(|v| v.is_empty()) {
                    db.set_setting(&part_key(other), &whole)?;
                }
            }
            db.set_setting(&whole_key, "")?;
        }
        db.set_setting(&part_key(part), pack_id.unwrap_or(""))?;
        drop(db);
        self.invalidate_theme();
        Ok(())
    }
}
