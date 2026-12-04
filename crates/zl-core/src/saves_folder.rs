//! Exporting a whole shared folder of an emulator as it is now (`docs/spec/saves.md` §8), such as
//! Eden's folder with the saves of every Switch game. Each game is versioned on its own; the whole
//! folder is only exported, as a ZIP that can be imported back, and leaves no version in the vault.

use zl_platforms::SaveKind;
use zl_saves::{capture, Manifest};

use crate::error::CoreError;
use crate::libretro::now_secs;
use crate::saves::kind_text;
use crate::saves_types::ScopeRef;
use crate::Service;

impl Service {
    /// Writes what the shared `location` of `emulator` holds now as a ZIP in the export folder and
    /// returns its path; `None` when it holds no file.
    pub fn export_shared_now(
        &self,
        emulator: &str,
        location: &str,
        packages: &[String],
    ) -> Result<Option<String>, CoreError> {
        if self.location_kind(emulator, location) != Some(SaveKind::Shared) {
            return Err(CoreError::NotFound);
        }
        let _busy = self.saves_busy();
        let scope = ScopeRef {
            emulator: emulator.to_string(),
            location: location.to_string(),
            game_id: None,
        };
        let (unit, _) = self.resolve_unit(&scope, packages)?;
        if unit.files.is_empty() {
            return Ok(None);
        }
        let blobs = self.blobs()?;
        let cap = capture(self.save_access().as_ref(), &blobs, &unit.root, &unit.files)?;
        let kind = kind_text(SaveKind::Shared);
        let mut manifest = Manifest::new(emulator, location, kind, &unit.platform, &cap.files);
        manifest.created = now_secs();
        let name = file_name(&format!("{emulator}-{location}-{}", manifest.created));
        let written = self.write_export_zip(&manifest, &name);
        // The capture put the files in the store; no version keeps them.
        self.collect_blobs()?;
        written.map(Some)
    }
}

/// `raw` with every character but ASCII letters, digits, `-` and `.` made `_`.
fn file_name(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
