//! Exporting the theme in use as a ZIP that the importer takes back: the theme's folder, every
//! pack it uses (its own references, the packs chosen per layer and per smart folder part) in the
//! data folder's layout, and a selection file that lets the import choose them again.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{json, Map, Value};
use zl_theme::{export_zip, list_installed, AssetCategory, ExportFolder, StringEnum};

use crate::error::CoreError;
use crate::theme_files::{pack_key, KEY_ACTIVE_THEME, LAYERS};
use crate::theme_parts::{part_key, SmartFolderPart};
use crate::Service;

/// Name of the selection file at the root of an exported archive (our extension: Cocoon
/// ignores files it does not know). It names the theme and the packs chosen per layer and part.
pub(crate) const SELECTION_FILE: &str = "zl-selection.json";

/// The theme and the packs in use, as written in the selection file.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    /// Id of the theme.
    pub theme: String,
    /// Pack chosen per layer, by category name.
    pub packs: BTreeMap<String, String>,
    /// Smart folder pack chosen per part, by part name.
    pub parts: BTreeMap<String, String>,
}

impl Selection {
    /// The JSON text of the selection.
    fn to_json(&self) -> Vec<u8> {
        let map = |m: &BTreeMap<String, String>| {
            Value::Object(m.iter().map(|(k, v)| (k.clone(), json!(v))).collect())
        };
        let value =
            json!({ "theme": self.theme, "packs": map(&self.packs), "parts": map(&self.parts) });
        serde_json::to_vec_pretty(&value).unwrap_or_default()
    }

    /// Reads a selection file; `None` when it is missing or has no theme.
    pub(crate) fn read(path: &Path) -> Option<Selection> {
        let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        let texts = |key: &str| -> BTreeMap<String, String> {
            value
                .get(key)
                .and_then(Value::as_object)
                .map(Map::iter)
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect()
        };
        let theme = value.get("theme")?.as_str()?.to_string();
        Some(Selection {
            theme,
            packs: texts("packs"),
            parts: texts("parts"),
        })
    }
}

/// The `builtin_theme` error: the built-in theme is in use (or the chosen one is gone), so there
/// is no theme folder to export.
fn builtin_theme() -> CoreError {
    CoreError::Theme {
        code: "builtin_theme".to_string(),
    }
}

impl Service {
    /// The theme in use and the packs chosen for it, from the settings.
    fn current_selection(&self) -> Option<Selection> {
        let theme = self.theme_setting(KEY_ACTIVE_THEME)?;
        let packs = LAYERS
            .iter()
            .filter_map(|&c| Some((c.as_str().to_string(), self.theme_setting(&pack_key(c))?)))
            .collect();
        let parts = SmartFolderPart::ALL
            .iter()
            .filter_map(|&p| Some((p.as_str().to_string(), self.theme_setting(&part_key(p))?)))
            .collect();
        Some(Selection {
            theme,
            packs,
            parts,
        })
    }

    /// Writes the theme in use to the ZIP `dest`: its folder under `themes/<id>/`, each pack it
    /// uses under `assets/<category>/<id>/`, and the selection file. The built-in theme cannot
    /// be exported (`builtin_theme`). Returns the number of files written.
    pub fn export_theme_zip(&self, dest: &str) -> Result<u32, CoreError> {
        let selection = self.current_selection().ok_or_else(builtin_theme)?;
        let theme_dir = self.data_dir.join("themes").join(&selection.theme);
        if !theme_dir.join("theme.json").is_file() {
            return Err(builtin_theme());
        }
        let content = list_installed(&self.data_dir);
        let refs = self
            .theme_package()
            .and_then(|p| p.manifest)
            .and_then(|m| m.asset_refs)
            .unwrap_or_default();
        let mut wanted: Vec<(AssetCategory, String)> =
            refs.into_iter().map(|r| (r.category, r.id)).collect();
        for (category, id) in &selection.packs {
            wanted.extend(AssetCategory::parse_text(category).map(|c| (c, id.clone())));
        }
        let folder = AssetCategory::SmartFolders;
        wanted.extend(selection.parts.values().map(|id| (folder, id.clone())));
        wanted.sort();
        wanted.dedup();
        let mut folders = vec![ExportFolder {
            dir: &theme_dir,
            prefix: format!("themes/{}", selection.theme),
        }];
        folders.extend(
            content
                .packs
                .iter()
                .filter(|p| wanted.contains(&(p.category, p.id.clone())))
                .map(|p| ExportFolder {
                    dir: &p.dir,
                    prefix: format!("assets/{}/{}", p.category.as_str(), p.id),
                }),
        );
        let json = selection.to_json();
        export_zip(&folders, &[(SELECTION_FILE, &json)], Path::new(dest)).map_err(CoreError::from)
    }

    /// Chooses again the theme and packs of an exported archive's selection, once its folders
    /// are installed. The user's settings are kept (only the look changes); a pack that is not
    /// installed is skipped. `true` when the theme was applied.
    pub(crate) fn restore_selection(&self, selection: &Selection) -> bool {
        if self.apply_theme(Some(&selection.theme), false).is_err() {
            return false;
        }
        for (category, id) in &selection.packs {
            if let Some(c) = AssetCategory::parse_text(category) {
                let _ = self.set_layer_pack(c, Some(id));
            }
        }
        for (name, id) in &selection.parts {
            if let Some(&part) = SmartFolderPart::ALL.iter().find(|p| p.as_str() == name) {
                let _ = self.set_smart_folder_pack(part, Some(id));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Selection;

    /// A selection written to JSON reads back the same.
    #[test]
    fn selection_round_trips() -> Result<(), Box<dyn std::error::Error>> {
        let mut sel = Selection {
            theme: "wiive-95ab15".to_string(),
            ..Selection::default()
        };
        sel.packs.insert("sounds".into(), "chime".into());
        sel.parts.insert("hero".into(), "photos".into());
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("sel.json");
        std::fs::write(&path, sel.to_json())?;
        assert_eq!(Selection::read(&path), Some(sel));
        std::fs::write(&path, br#"{"packs":{}}"#)?;
        assert_eq!(Selection::read(&path), None);
        Ok(())
    }
}
