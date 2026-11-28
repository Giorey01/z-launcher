//! The saves vault as the apps use it (RF-33, RF-57..60, RF-81): which emulators have saves and
//! whether they can be reached, the scopes of a game and of the vault, and the settings of the
//! vault. Snapshots, restore and transfers are in `saves_ops`. The rules are in
//! `docs/spec/saves.md`.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zl_config::saves as cfg;
use zl_db::{Game, SnapshotRow};
use zl_platforms::{InstalledEmulator, SaveKind};
use zl_saves::{
    applies_to, emulator_reports, game_scopes, shared_scopes, BlobStore, EmulatorReport, Env,
    FileAccess, GameKey, Gathered, LocalFs, Reach, SaveError, Unit,
};

use crate::error::CoreError;
use crate::saves_types::{
    GameSaves, SaveEmulator, SaveFileView, SaveScope, SaveVersion, ScopeRef, Vault, VaultConsole,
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
}

impl Default for Runtime {
    /// Everything reachable through `std::fs` until the app registers its own access.
    fn default() -> Self {
        Runtime {
            access: Mutex::new(Arc::new(LocalFs::new(cfg::DEFAULT_STORAGE_ROOT))),
            blobs: Mutex::new(None),
            busy: Mutex::new(()),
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

    /// The installed emulators among `packages` and the folders the user chose.
    pub(crate) fn save_env(
        &self,
        packages: &[String],
    ) -> Result<(Vec<InstalledEmulator>, HashMap<String, String>), CoreError> {
        let installed = self.platforms.detect_installed(packages).installed;
        Ok((installed, self.db().save_folders()?))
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
            title_id: (game.platform_id == "switch")
                .then(|| zl_library::switch_base_title_id(name))
                .flatten(),
            platform: game.platform_id.clone(),
        }
    }

    /// The installed emulators that have save data, with whether their folders can be read.
    pub fn save_emulators(&self, packages: &[String]) -> Result<Vec<SaveEmulator>, CoreError> {
        let (installed, folders) = self.save_env(packages)?;
        let env = Env {
            installed: &installed,
            user_folders: &folders,
        };
        let reports = emulator_reports(&self.platforms, self.save_access().as_ref(), &env);
        Ok(reports.into_iter().map(emulator_view).collect())
    }

    /// The scopes that concern a game: its locations and the shared ones of its console, with
    /// what they hold now and their versions.
    pub fn game_saves(&self, game_id: i64, packages: &[String]) -> Result<GameSaves, CoreError> {
        let game = self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
        let (installed, folders) = self.save_env(packages)?;
        let env = Env {
            installed: &installed,
            user_folders: &folders,
        };
        let got = game_scopes(
            &self.platforms,
            self.save_access().as_ref(),
            &env,
            &self.game_key(&game),
        );
        let mut scopes = self.scope_views(&got, Some(&game))?;
        scopes.extend(self.blocked_views(&got.reports, &game)?);
        Ok(GameSaves {
            emulators: got.reports.into_iter().map(emulator_view).collect(),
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

    /// The vault: every shared scope that can be read, and every scope that has versions, by
    /// console. An emulator out of reach shows its scopes with the reach code.
    pub fn vault(&self, packages: &[String]) -> Result<Vault, CoreError> {
        let (installed, folders) = self.save_env(packages)?;
        let env = Env {
            installed: &installed,
            user_folders: &folders,
        };
        let got = shared_scopes(&self.platforms, self.save_access().as_ref(), &env);
        let blocked: HashMap<&str, &EmulatorReport> = got
            .reports
            .iter()
            .filter(|r| r.reach != Reach::Ready)
            .map(|r| (r.id.as_str(), r))
            .collect();
        let mut scopes: BTreeMap<ScopeKey, SaveScope> = BTreeMap::new();
        for rows in self.snapshot_groups()?.values() {
            let scope = self.versioned_view(rows, &blocked)?;
            scopes.insert(key_of(&scope.scope), scope);
        }
        for view in self.scope_views(&got, None)? {
            scopes.insert(key_of(&view.scope), view);
        }
        Ok(Vault {
            emulators: got.reports.into_iter().map(emulator_view).collect(),
            consoles: group_by_console(scopes.into_values().collect()),
        })
    }

    /// Every snapshot of the database grouped by scope, each group newest first.
    fn snapshot_groups(&self) -> Result<BTreeMap<ScopeKey, Vec<SnapshotRow>>, CoreError> {
        let mut groups: BTreeMap<ScopeKey, Vec<SnapshotRow>> = BTreeMap::new();
        for row in self.db().all_snapshots()? {
            let key = (
                row.emulator_id.clone(),
                row.location_id.clone(),
                row.game_id,
            );
            groups.entry(key).or_default().push(row);
        }
        Ok(groups)
    }

    /// The view of a scope known only by its versions.
    fn versioned_view(
        &self,
        rows: &[SnapshotRow],
        blocked: &HashMap<&str, &EmulatorReport>,
    ) -> Result<SaveScope, CoreError> {
        let first = &rows[0];
        let game = match first.game_id {
            Some(id) => self.db().game(id)?,
            None => None,
        };
        let scope = ScopeRef {
            emulator: first.emulator_id.clone(),
            location: first.location_id.clone(),
            game_id: first.game_id,
        };
        let unreachable = blocked
            .get(first.emulator_id.as_str())
            .map(|r| r.reach.code().to_string());
        self.empty_view(scope, game.as_ref(), None, unreachable)
    }
}

impl Service {
    /// Whether a snapshot is taken when a game ends (on unless the user turned it off).
    pub fn saves_auto_snapshot(&self) -> Result<bool, CoreError> {
        Ok(self.db().setting(cfg::SETTING_AUTO_SNAPSHOT)?.as_deref() != Some("0"))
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
        Ok(self.db().set_save_folder(emulator, path)?)
    }
}

/// The key a scope is stored under in a map: emulator, location, game.
type ScopeKey = (String, String, Option<i64>);

/// The key of a scope.
fn key_of(scope: &ScopeRef) -> ScopeKey {
    (
        scope.emulator.clone(),
        scope.location.clone(),
        scope.game_id,
    )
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

/// The view of an emulator's report.
fn emulator_view(report: EmulatorReport) -> SaveEmulator {
    SaveEmulator {
        id: report.id,
        name: report.name,
        reach: report.reach.code().to_string(),
        base: report.base,
        user_folder: report.user_folder,
        verified: report.verified,
        note: report.note,
    }
}

/// Groups scopes by console, consoles in order of their ids, scopes by emulator and label.
fn group_by_console(mut scopes: Vec<SaveScope>) -> Vec<VaultConsole> {
    scopes.sort_by(|a, b| {
        (&a.platform, &a.emulator_name, &a.label, &a.game_title).cmp(&(
            &b.platform,
            &b.emulator_name,
            &b.label,
            &b.game_title,
        ))
    });
    let mut out: Vec<VaultConsole> = Vec::new();
    for scope in scopes {
        match out.last_mut() {
            Some(last) if last.platform == scope.platform => last.scopes.push(scope),
            _ => out.push(VaultConsole {
                platform: scope.platform.clone(),
                scopes: vec![scope],
            }),
        }
    }
    out
}
