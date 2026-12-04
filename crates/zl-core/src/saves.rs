//! The saves vault as the apps use it (RF-33, RF-57..60, RF-81): which emulators have saves and
//! whether they can be reached, the scopes of a game and the settings of the vault. The games
//! that have saves are in `saves_games`; snapshots, restore and transfers in `saves_ops`. The rules are in
//! `docs/spec/saves.md`.

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zl_config::saves as cfg;
use zl_db::{Game, SnapshotRow};
use zl_platforms::{InstalledEmulator, SaveKind};
use zl_saves::{
    applies_to, emulator_reports, game_scopes, BlobStore, EmulatorReport, Env, FileAccess,
    FoundBases, GameKey, Gathered, LocalFs, Reach, SaveError, Unit,
};

use crate::error::CoreError;
use crate::saves_types::{
    GameSaves, SaveEmulator, SaveFileView, SaveFolder, SaveScope, SaveVersion, ScopeRef,
};
use crate::Service;

/// What the vault keeps between calls: the access the app registered, the store of blobs (opened
/// on first use) and a lock so two operations on the files never interleave.
pub(crate) struct Runtime {
    /// How the emulators' files are reached.
    access: Mutex<Arc<dyn FileAccess>>,
    /// The blob store.
    blobs: Mutex<Option<Arc<BlobStore>>>,
    /// Held by every operation that reads or writes emulator files and the store.
    pub(crate) busy: Mutex<()>,
    /// What the searches for the emulators' folders found.
    pub(crate) found: FoundBases,
}

impl Default for Runtime {
    /// Everything reachable through `std::fs` until the app registers its own access.
    fn default() -> Self {
        Runtime {
            access: Mutex::new(Arc::new(LocalFs::new(cfg::DEFAULT_STORAGE_ROOT))),
            blobs: Mutex::new(None),
            busy: Mutex::new(()),
            found: FoundBases::default(),
        }
    }
}

impl From<SaveError> for CoreError {
    /// Keeps the code of the failure.
    fn from(e: SaveError) -> Self {
        CoreError::Saves {
            code: match &e {
                SaveError::Unreachable(reach) => reach.code().to_string(),
                other => other.code().to_string(),
            },
        }
    }
}

/// The owned parts of an [`Env`].
pub(crate) struct SaveSetup {
    /// The installed emulators.
    installed: Vec<InstalledEmulator>,
    /// The folder the user chose for each emulator.
    folders: HashMap<String, String>,
    /// The enabled ROM folders.
    roots: Vec<String>,
}

impl SaveSetup {
    /// The environment of a search.
    pub(crate) fn env<'a>(&'a self, found: &'a FoundBases) -> Env<'a> {
        Env {
            installed: &self.installed,
            user_folders: &self.folders,
            roots: &self.roots,
            found: Some(found),
        }
    }
}

impl Service {
    /// Uses `access` to reach the emulators' files from now on (the app implements it).
    pub fn set_save_access(&self, access: Arc<dyn FileAccess>) {
        *self
            .saves
            .access
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = access;
    }

    /// The access in use.
    pub(crate) fn save_access(&self) -> Arc<dyn FileAccess> {
        self.saves
            .access
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The blob store, opened on first use.
    pub(crate) fn blobs(&self) -> Result<Arc<BlobStore>, CoreError> {
        let mut slot = self
            .saves
            .blobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(store) = slot.as_ref() {
            return Ok(store.clone());
        }
        let store = Arc::new(BlobStore::open(&self.data_dir.join(cfg::STORE_DIR))?);
        *slot = Some(store.clone());
        Ok(store)
    }

    /// Takes the lock of the vault's operations.
    pub(crate) fn saves_busy(&self) -> MutexGuard<'_, ()> {
        self.saves
            .busy
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// What a search for saves starts from: the installed emulators among `packages`, the
    /// folders the user chose and the ROM folders.
    pub(crate) fn save_env(&self, packages: &[String]) -> Result<SaveSetup, CoreError> {
        let installed = self.platforms.detect_installed(packages).installed;
        let db = self.db();
        let roots = db.list_roots()?.into_iter().filter(|r| r.enabled);
        Ok(SaveSetup {
            installed,
            folders: db.save_folders()?,
            roots: roots.map(|r| r.path).collect(),
        })
    }

    /// The values a game gives to the variables of a location.
    pub(crate) fn game_key(&self, game: &Game) -> GameKey {
        let path = std::path::Path::new(&game.path);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        GameKey {
            stem: path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string(),
            title_id: match game.platform_id.as_str() {
                "switch" => zl_library::switch_base_title_id(name),
                "n3ds" => n3ds_title_of(path),
                _ => None,
            },
            platform: game.platform_id.clone(),
        }
    }

    /// The installed emulators that have save data, with whether their folders can be read.
    pub fn save_emulators(&self, packages: &[String]) -> Result<Vec<SaveEmulator>, CoreError> {
        let setup = self.save_env(packages)?;
        let env = setup.env(&self.saves.found);
        let reports = emulator_reports(&self.platforms, self.save_access().as_ref(), &env);
        Ok(reports.into_iter().map(|r| self.emulator_view(r)).collect())
    }

    /// The scopes that concern a game: its locations and the shared ones of its console, with
    /// what they hold now and their versions.
    pub fn game_saves(&self, game_id: i64, packages: &[String]) -> Result<GameSaves, CoreError> {
        let game = self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
        let setup = self.save_env(packages)?;
        let env = setup.env(&self.saves.found);
        let got = game_scopes(
            &self.platforms,
            self.save_access().as_ref(),
            &env,
            &self.game_key(&game),
        );
        let mut scopes = self.scope_views(&got, Some(&game))?;
        scopes.extend(self.blocked_views(&got.reports, &game)?);
        Ok(GameSaves {
            emulators: got
                .reports
                .into_iter()
                .map(|r| self.emulator_view(r))
                .collect(),
            scopes,
        })
    }

    /// The scopes of the emulators that cannot be reached, for a game: the locations that concern
    /// its console, each with its versions and the reach code.
    fn blocked_views(
        &self,
        reports: &[EmulatorReport],
        game: &Game,
    ) -> Result<Vec<SaveScope>, CoreError> {
        let mut out = Vec::new();
        for report in reports.iter().filter(|r| r.reach != Reach::Ready) {
            let (Some(data), Some(emu)) = (
                self.platforms.save_data(&report.id),
                self.platforms.emulator(&report.id),
            ) else {
                continue;
            };
            let here = data
                .locations
                .iter()
                .filter(|l| applies_to(l, &emu.platforms, &game.platform_id));
            for loc in here {
                let game_id = (loc.kind == SaveKind::PerGame).then_some(game.id);
                let scope = ScopeRef {
                    emulator: report.id.clone(),
                    location: loc.id.clone(),
                    game_id,
                };
                out.push(self.empty_view(
                    scope,
                    Some(game),
                    None,
                    Some(report.reach.code().to_string()),
                )?);
            }
        }
        Ok(out)
    }

    /// The views of the units of a gathering, with their versions; the problems come as scopes
    /// with a problem code.
    fn scope_views(
        &self,
        got: &Gathered,
        game: Option<&Game>,
    ) -> Result<Vec<SaveScope>, CoreError> {
        let mut out = Vec::new();
        for unit in &got.units {
            let game_id = (unit.kind == SaveKind::PerGame)
                .then(|| game.map(|g| g.id))
                .flatten();
            out.push(self.unit_view(unit, game_id, game, None)?);
        }
        for (emulator, location, error) in &got.problems {
            let kind = self.location_kind(emulator, location);
            let game_id = (kind == Some(SaveKind::PerGame))
                .then(|| game.map(|g| g.id))
                .flatten();
            let scope = ScopeRef {
                emulator: emulator.clone(),
                location: location.clone(),
                game_id,
            };
            out.push(self.empty_view(scope, game, Some(error.code().to_string()), None)?);
        }
        Ok(out)
    }

    /// The kind of a location in the data.
    pub(crate) fn location_kind(&self, emulator: &str, location: &str) -> Option<SaveKind> {
        let data = self.platforms.save_data(emulator)?;
        data.locations
            .iter()
            .find(|l| l.id == location)
            .map(|l| l.kind)
    }

    /// The view of a unit with its versions.
    fn unit_view(
        &self,
        unit: &Unit,
        game_id: Option<i64>,
        game: Option<&Game>,
        unreachable: Option<String>,
    ) -> Result<SaveScope, CoreError> {
        let rows = self
            .db()
            .scope_snapshots(&unit.emulator, &unit.location, game_id)?;
        Ok(SaveScope {
            scope: ScopeRef {
                emulator: unit.emulator.clone(),
                location: unit.location.clone(),
                game_id,
            },
            emulator_name: self.emulator_name(&unit.emulator),
            label: unit.label.clone(),
            kind: kind_text(unit.kind).to_string(),
            platform: unit.platform.clone(),
            game_title: game_id.and(game).map(|g| g.title.clone()),
            files: unit
                .files
                .iter()
                .map(|f| SaveFileView {
                    path: f.rel.clone(),
                    size: f.size,
                    mtime_ms: f.mtime_ms,
                })
                .collect(),
            bytes: unit.files.iter().map(|f| f.size).sum(),
            versions: rows.iter().map(version_view).collect(),
            active: self.active_version(&unit.files, &rows)?,
            problem: None,
            unreachable,
        })
    }

    /// The view of a scope that has no live files (a problem, or an emulator out of reach).
    fn empty_view(
        &self,
        scope: ScopeRef,
        game: Option<&Game>,
        problem: Option<String>,
        unreachable: Option<String>,
    ) -> Result<SaveScope, CoreError> {
        let rows = self
            .db()
            .scope_snapshots(&scope.emulator, &scope.location, scope.game_id)?;
        let data = self.platforms.save_data(&scope.emulator);
        let loc = data.and_then(|d| d.locations.iter().find(|l| l.id == scope.location));
        let platform = game
            .map(|g| g.platform_id.clone())
            .or_else(|| rows.first().map(|r| r.platform_id.clone()));
        Ok(SaveScope {
            emulator_name: self.emulator_name(&scope.emulator),
            label: loc.map_or_else(|| scope.location.clone(), |l| l.label.clone()),
            kind: kind_text(loc.map_or(SaveKind::Shared, |l| l.kind)).to_string(),
            platform: platform.unwrap_or_default(),
            game_title: scope.game_id.and(game).map(|g| g.title.clone()),
            files: Vec::new(),
            bytes: 0,
            versions: rows.iter().map(version_view).collect(),
            active: None,
            problem,
            unreachable,
            scope,
        })
    }

    /// The display name of an emulator.
    pub(crate) fn emulator_name(&self, id: &str) -> String {
        self.platforms
            .emulator(id)
            .map_or_else(|| id.to_string(), |e| e.name.clone())
    }
}

impl Service {
    /// Whether a snapshot is taken when a game ends (on unless the user turned it off).
    pub fn saves_auto_snapshot(&self) -> Result<bool, CoreError> {
        Ok(self.db().setting(cfg::SETTING_AUTO_SNAPSHOT)?.as_deref() != Some("0"))
    }

    /// Tells the vault the files may have changed outside the launcher (it comes back to the
    /// foreground): the emulators whose folder was searched for in vain are searched again.
    pub fn saves_files_changed(&self) {
        self.saves.found.forget_misses();
    }

    /// Turns the snapshot at the end of a game on or off.
    pub fn set_saves_auto_snapshot(&self, on: bool) -> Result<(), CoreError> {
        Ok(self
            .db()
            .set_setting(cfg::SETTING_AUTO_SNAPSHOT, if on { "1" } else { "0" })?)
    }

    /// Sets the folder the user chose for an emulator's saves (`None` removes it).
    pub fn set_save_folder(&self, emulator: &str, path: Option<&str>) -> Result<(), CoreError> {
        self.platforms
            .save_data(emulator)
            .ok_or(CoreError::NotFound)?;
        let path = path
            .map(|p| p.trim().trim_end_matches('/'))
            .filter(|p| p.starts_with('/'));
        self.db().set_save_folder(emulator, path)?;
        self.saves.found.forget();
        Ok(())
    }
}

/// The title id in the header of the 3DS image at `path`, when it can be read.
fn n3ds_title_of(path: &std::path::Path) -> Option<String> {
    let mut header = [0u8; zl_library::N3DS_HEADER_BYTES];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut header))
        .ok()?;
    zl_library::n3ds_title_id(&header)
}

/// The spelling of a kind in the views.
pub(crate) fn kind_text(kind: SaveKind) -> &'static str {
    match kind {
        SaveKind::PerGame => "per_game",
        SaveKind::Shared => "shared",
    }
}

/// The view of a snapshot row.
fn version_view(row: &SnapshotRow) -> SaveVersion {
    SaveVersion {
        id: row.id,
        created_at: row.created_at,
        reason: row.reason.clone(),
        label: row.label.clone(),
        pinned: row.pinned,
        size: u64::try_from(row.size).unwrap_or(0),
        file_count: u32::try_from(row.file_count).unwrap_or(0),
    }
}

impl Service {
    /// The view of an emulator's report, with its shared folders (to export whole).
    pub(crate) fn emulator_view(&self, report: EmulatorReport) -> SaveEmulator {
        let shared = self
            .platforms
            .save_data(&report.id)
            .map(|d| d.locations.iter().filter(|l| l.kind == SaveKind::Shared))
            .into_iter()
            .flatten()
            .map(|l| SaveFolder {
                id: l.id.clone(),
                label: l.label.clone(),
            })
            .collect();
        SaveEmulator {
            id: report.id,
            name: report.name,
            reach: report.reach.code().to_string(),
            base: report.base,
            user_folder: report.user_folder,
            verified: report.verified,
            note: report.note,
            shared,
        }
    }
}
