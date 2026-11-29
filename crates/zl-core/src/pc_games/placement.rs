//! Placing a game folder in a client's storage folder that only Shizuku can write
//! (`docs/spec/pc-games.md` §3.6).
//!
//! The core cannot use Shizuku, so for such a storage folder the pipeline stops before it moves
//! anything and answers with a [`PcPlacement`]: the plan (where the folder is, where it goes, move
//! or copy). The app does the file work with its privileged service, then calls
//! [`Service::finish_pc_placement`] with the same plan, which checks it against the settings again,
//! writes the game file and rescans.

use std::path::{Component, Path, PathBuf};

use zl_library::ScanProgress;
use zl_platforms::PcStrategy;
use zl_saves::Tier;

use super::add::{Extras, Failure};
use super::PcAddOutcome;
use super::PcError;
use crate::app_games::file_stem;
use crate::error::CoreError;
use crate::Service;

/// What the app has to do with its privileged file service before the game can be written down.
/// Nothing was moved or written when the core made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcPlacement {
    /// The client (emulator id) the game goes to.
    pub client: String,
    /// The title of the game, for its file.
    pub title: String,
    /// The game folder to place (a folder the app can read, outside `Android/data`).
    pub source: PathBuf,
    /// Where it goes: an immediate sub-folder of the client's storage folder, which is inside
    /// `Android/data` or `Android/obb`; it does not exist yet.
    pub target: PathBuf,
    /// The exe inside the folder, relative to it, with `/`.
    pub exe_relative: String,
    /// Keep the source (copy) instead of removing it (move).
    pub copy_instead: bool,
}

/// Whether `path` is a relative path made only of ordinary names (no `..`, no root).
fn plain_relative(path: &str) -> bool {
    let p = Path::new(path);
    !path.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)))
}

impl Service {
    /// Whether `path` is inside `Android/data` or `Android/obb`, the folders Android keeps from
    /// apps (the same rule as the saves, `zl_saves::Tier`).
    pub fn pc_path_restricted(&self, path: &str) -> bool {
        Tier::of(path) == Tier::Restricted
    }

    /// Finishes an add the core answered with [`PcAddOutcome::NeedsPlacement`], once the app has
    /// put the folder at `placement.target`: writes the game file and rescans. The plan is
    /// checked against the settings again (it comes back from the app): the client must take
    /// games as a scanned folder, the target must be an immediate sub-folder of its storage folder
    /// and the exe a plain relative path, else `InvalidInput`. The folder itself is not looked at
    /// (the core cannot read it); `AlreadyAdded` still applies.
    pub fn finish_pc_placement(
        &self,
        placement: &PcPlacement,
        progress: &dyn ScanProgress,
    ) -> Result<PcAddOutcome, CoreError> {
        match self.finish_placement_inner(placement, progress) {
            Ok(game_id) => Ok(PcAddOutcome::Added { game_id }),
            Err(Failure::Refused(error)) => Ok(PcAddOutcome::Refused { error }),
            Err(Failure::Core(e)) => Err(e),
            Err(Failure::Placement(_)) => Err(CoreError::InvalidInput),
        }
    }

    /// The checks and the writing of [`Service::finish_pc_placement`].
    fn finish_placement_inner(
        &self,
        placement: &PcPlacement,
        progress: &dyn ScanProgress,
    ) -> Result<i64, Failure> {
        let client = placement.client.as_str();
        if self.pc_import_of(client).map(|i| i.strategy) != Some(PcStrategy::ScannedFolder) {
            return Err(CoreError::InvalidInput.into());
        }
        let storage = self.pc_storage(client)?.ok_or(PcError::StorageNotSet)?;
        let inside = placement.target.parent() == Some(Path::new(&storage));
        if !inside || !self.pc_path_restricted(&storage) || !plain_relative(&placement.exe_relative)
        {
            return Err(CoreError::InvalidInput.into());
        }
        let stem = file_stem(&placement.title).ok_or(CoreError::InvalidInput)?;
        let root = self.roots()?.into_iter().find(|r| r.enabled);
        let root = PathBuf::from(root.ok_or(CoreError::NotFound)?.path);
        let exe = placement.target.join(&placement.exe_relative);
        if let Some(game_id) = self.pc_game_with_exe(&exe)? {
            return Err(PcError::AlreadyAdded { game_id }.into());
        }
        let extras = Extras {
            game_id: None,
            client,
            exe_rel: None,
            container: None,
            shortcut: None,
        };
        self.write_game_file(&root, &stem, &exe, &extras, progress)
    }
}
