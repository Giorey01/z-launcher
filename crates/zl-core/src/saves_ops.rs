//! What the vault does to files: snapshots (by hand and at the end of a game), safe restore,
//! pin, label and delete, import and export (`docs/spec/saves.md` §6 to §8).

use std::cell::Cell;
use std::fs::File;
use std::path::Path;

use zl_config::saves as cfg;
use zl_db::{Game, NewSnapshot, SnapshotFile, SnapshotRow};
use zl_platforms::SaveKind;
use zl_saves::{
    capture, digest_of, export_raw, export_zip, game_scopes, import_raw, import_zip, restore,
    retention, shared_scopes, FileRecord, Imported, Manifest, Reach, Reason, Restore, SaveError,
    Unit,
};

use crate::error::CoreError;
use crate::libretro::now_secs;
use crate::saves_types::{RestoreReport, ScopeOutcome, ScopeRef};
use crate::Service;

/// What taking a snapshot of a unit did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Taken {
    /// A new snapshot.
    Created(i64),
    /// The scope is the same as its last snapshot.
    Unchanged,
    /// The scope holds no files.
    Empty,
    /// The scope is too big for an automatic snapshot.
    TooLarge,
}

impl Service {
    /// Finds the unit a scope names, with its game: the scope's emulator must be installed and
    /// reachable ([`SaveError::Unreachable`] with the reason otherwise).
    pub(crate) fn resolve_unit(
        &self,
        scope: &ScopeRef,
        packages: &[String],
    ) -> Result<(Unit, Option<Game>), CoreError> {
        let game = match scope.game_id {
            Some(id) => Some(self.db().game(id)?.ok_or(CoreError::NotFound)?),
            None => None,
        };
        let setup = self.save_env(packages)?;
        let env = setup.env(&self.saves.found);
        let access = self.save_access();
        let got = match &game {
            Some(g) => game_scopes(&self.platforms, access.as_ref(), &env, &self.game_key(g)),
            None => shared_scopes(&self.platforms, access.as_ref(), &env),
        };
        let report = got
            .reports
            .iter()
            .find(|r| r.id == scope.emulator)
            .ok_or(CoreError::NotFound)?;
        if report.reach != Reach::Ready {
            return Err(SaveError::Unreachable(report.reach).into());
        }
        if let Some((_, _, e)) = got
            .problems
            .iter()
            .find(|(m, l, _)| *m == scope.emulator && *l == scope.location)
        {
            return Err(e.clone().into());
        }
        let unit = got
            .units
            .into_iter()
            .find(|u| u.emulator == scope.emulator && u.location == scope.location);
        match unit {
            Some(u) => Ok((u, game)),
            None if self.location_exists(scope) => Err(SaveError::NoGameKey.into()),
            None => Err(SaveError::NoSuchLocation.into()),
        }
    }

    /// Whether the data has the location a scope names.
    fn location_exists(&self, scope: &ScopeRef) -> bool {
        self.platforms
            .save_data(&scope.emulator)
            .is_some_and(|d| d.locations.iter().any(|l| l.id == scope.location))
    }

    /// Takes a snapshot of `unit` for `reason`. `auto` applies the limit of an automatic one.
    fn take_snapshot(
        &self,
        unit: &Unit,
        game_id: Option<i64>,
        reason: Reason,
        label: Option<&str>,
        auto: bool,
    ) -> Result<Taken, CoreError> {
        if unit.files.is_empty() {
            return Ok(Taken::Empty);
        }
        if auto && unit.files.iter().map(|f| f.size).sum::<u64>() > cfg::MAX_AUTO_SCOPE_BYTES {
            return Ok(Taken::TooLarge);
        }
        let blobs = self.blobs()?;
        let cap = capture(self.save_access().as_ref(), &blobs, &unit.root, &unit.files)?;
        let last = self
            .db()
            .scope_snapshots(&unit.emulator, &unit.location, game_id)?;
        if last.first().is_some_and(|l| l.digest == cap.digest) {
            return Ok(Taken::Unchanged);
        }
        let id = self.db().add_snapshot(&NewSnapshot {
            emulator_id: unit.emulator.clone(),
            location_id: unit.location.clone(),
            game_id,
            platform_id: unit.platform.clone(),
            created_at: now_secs(),
            reason: reason.as_str().to_string(),
            label: label.map(|l| l.chars().take(cfg::MAX_LABEL_CHARS).collect()),
            digest: cap.digest,
            files: cap.files.iter().map(file_row).collect(),
        })?;
        self.prune_scope(&unit.emulator, &unit.location, game_id)?;
        Ok(Taken::Created(id))
    }

    /// Applies the retention to a scope and removes the blobs nobody uses.
    fn prune_scope(
        &self,
        emulator: &str,
        location: &str,
        game_id: Option<i64>,
    ) -> Result<(), CoreError> {
        let rows = self.db().scope_snapshots(emulator, location, game_id)?;
        let metas: Vec<retention::Meta> = rows.iter().filter_map(meta_of).collect();
        let doomed = retention::prune(&metas);
        if !doomed.is_empty() {
            self.db().delete_snapshots(&doomed)?;
            self.collect_blobs()?;
        }
        Ok(())
    }

    /// Deletes the blobs no snapshot refers to.
    pub(crate) fn collect_blobs(&self) -> Result<(), CoreError> {
        let keep = self.db().referenced_blobs()?;
        self.blobs()?.retain(&keep)?;
        Ok(())
    }

    /// A snapshot of one scope, asked by the user.
    pub fn snapshot_scope(
        &self,
        scope: &ScopeRef,
        packages: &[String],
        label: Option<&str>,
    ) -> Result<ScopeOutcome, CoreError> {
        let _busy = self.saves_busy();
        let (unit, _) = self.resolve_unit(scope, packages)?;
        let taken = self.take_snapshot(&unit, scope.game_id, Reason::Manual, label, false)?;
        Ok(outcome_of(scope, Ok(taken)))
    }

    /// The snapshots at the end of a game: every scope of the game and of its console that can be
    /// read, with the reason `session_end`. Nothing fails the whole: each scope has its outcome.
    pub fn snapshot_after_game(
        &self,
        game_id: i64,
        packages: &[String],
    ) -> Result<Vec<ScopeOutcome>, CoreError> {
        if !self.saves_auto_snapshot()? {
            return Ok(Vec::new());
        }
        let _busy = self.saves_busy();
        let game = self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
        let setup = self.save_env(packages)?;
        let env = setup.env(&self.saves.found);
        let got = game_scopes(
            &self.platforms,
            self.save_access().as_ref(),
            &env,
            &self.game_key(&game),
        );
        let mut out: Vec<ScopeOutcome> = Vec::new();
        for unit in &got.units {
            let id = (unit.kind == SaveKind::PerGame).then_some(game_id);
            let scope = ScopeRef {
                emulator: unit.emulator.clone(),
                location: unit.location.clone(),
                game_id: id,
            };
            let taken = self.take_snapshot(unit, id, Reason::SessionEnd, None, true);
            out.push(outcome_of(&scope, taken.map_err(|e| code_of(&e))));
        }
        for report in got.reports.iter().filter(|r| r.reach != Reach::Ready) {
            let scope = ScopeRef {
                emulator: report.id.clone(),
                location: String::new(),
                game_id: Some(game_id),
            };
            out.push(unreachable_outcome(scope, report.reach));
        }
        Ok(out)
    }

    /// Restores a snapshot (§7): the blobs are checked, the current state is copied to a
    /// `before_restore` snapshot, the files are written and read back.
    pub fn restore_snapshot(
        &self,
        snapshot_id: i64,
        packages: &[String],
    ) -> Result<RestoreReport, CoreError> {
        let _busy = self.saves_busy();
        let row = self
            .db()
            .snapshot(snapshot_id)?
            .ok_or(CoreError::NotFound)?;
        let scope = scope_of(&row);
        let (unit, _) = self.resolve_unit(&scope, packages)?;
        let files: Vec<FileRecord> = self
            .db()
            .snapshot_files(snapshot_id)?
            .iter()
            .map(record_of)
            .collect();
        let blobs = self.blobs()?;
        let safety = Cell::new(None);
        let mut take = || {
            let taken = self
                .take_snapshot(&unit, scope.game_id, Reason::BeforeRestore, None, false)
                .map_err(|_| SaveError::SafetyFailed)?;
            if let Taken::Created(id) = taken {
                safety.set(Some(id));
            }
            Ok(())
        };
        let plan = Restore {
            root: &unit.root,
            files: &files,
            current: &unit.files,
            remove_extra: unit.kind == SaveKind::PerGame,
        };
        restore(self.save_access().as_ref(), &blobs, &plan, &mut take)?;
        Ok(RestoreReport {
            safety_snapshot: safety.get(),
            written: u32::try_from(files.len()).unwrap_or(u32::MAX),
        })
    }

    /// Pins or unpins a snapshot.
    pub fn pin_snapshot(&self, id: i64, pinned: bool) -> Result<(), CoreError> {
        self.db().snapshot(id)?.ok_or(CoreError::NotFound)?;
        Ok(self.db().set_snapshot_pinned(id, pinned)?)
    }

    /// Sets or clears the label of a snapshot.
    pub fn label_snapshot(&self, id: i64, label: Option<&str>) -> Result<(), CoreError> {
        self.db().snapshot(id)?.ok_or(CoreError::NotFound)?;
        let label = label.map(str::trim).filter(|l| !l.is_empty());
        let label: Option<String> = label.map(|l| l.chars().take(cfg::MAX_LABEL_CHARS).collect());
        Ok(self.db().set_snapshot_label(id, label.as_deref())?)
    }

    /// Deletes a snapshot (a pinned one too: the user asked) and the blobs only it used.
    pub fn delete_snapshot(&self, id: i64) -> Result<(), CoreError> {
        let _busy = self.saves_busy();
        self.db().snapshot(id)?.ok_or(CoreError::NotFound)?;
        self.db().delete_snapshots(&[id])?;
        self.collect_blobs()
    }
}

/// The record a snapshot file is stored as.
fn file_row(f: &FileRecord) -> SnapshotFile {
    SnapshotFile {
        path: f.path.clone(),
        size: i64::try_from(f.size).unwrap_or(i64::MAX),
        sha256: f.sha256.clone(),
        mtime_ms: f.mtime_ms,
    }
}

/// The record of a stored file.
fn record_of(f: &SnapshotFile) -> FileRecord {
    FileRecord {
        path: f.path.clone(),
        size: u64::try_from(f.size).unwrap_or(0),
        sha256: f.sha256.clone(),
        mtime_ms: f.mtime_ms,
    }
}

/// What retention needs of a row; a row with a reason this build does not know is left alone.
fn meta_of(row: &SnapshotRow) -> Option<retention::Meta> {
    Some(retention::Meta {
        id: row.id,
        reason: Reason::parse(&row.reason)?,
        pinned: row.pinned,
        created_at: row.created_at,
    })
}

/// The scope a snapshot belongs to.
fn scope_of(row: &SnapshotRow) -> ScopeRef {
    ScopeRef {
        emulator: row.emulator_id.clone(),
        location: row.location_id.clone(),
        game_id: row.game_id,
    }
}

/// The code of a failure, for an outcome.
fn code_of(e: &CoreError) -> String {
    match e {
        CoreError::Saves { code } => code.clone(),
        other => other.to_string(),
    }
}

/// An outcome saying the emulator cannot be reached.
fn unreachable_outcome(scope: ScopeRef, reach: Reach) -> ScopeOutcome {
    ScopeOutcome {
        scope,
        status: "UNREACHABLE".to_string(),
        detail: Some(reach.code().to_string()),
        snapshot_id: None,
    }
}

/// The outcome of a snapshot, or the code of why it failed.
fn outcome_of(scope: &ScopeRef, taken: Result<Taken, String>) -> ScopeOutcome {
    let (status, detail, id) = match taken {
        Ok(Taken::Created(id)) => ("CREATED", None, Some(id)),
        Ok(Taken::Unchanged) => ("UNCHANGED", None, None),
        Ok(Taken::Empty) => ("EMPTY", None, None),
        Ok(Taken::TooLarge) => ("TOO_LARGE", None, None),
        Err(code) => ("FAILED", Some(code), None),
    };
    ScopeOutcome {
        scope: scope.clone(),
        status: status.to_string(),
        detail,
        snapshot_id: id,
    }
}

/// The digest of the files of an import, for the row.
fn import_digest(imported: &Imported) -> String {
    digest_of(&imported.files)
}

impl Service {
    /// Writes the snapshot `id` as a ZIP under the export folder of the shared storage and gives
    /// the path of the file.
    pub fn export_snapshot_zip(&self, id: i64) -> Result<String, CoreError> {
        let _busy = self.saves_busy();
        let (row, files) = self.snapshot_with_files(id)?;
        let name = export_name(&row, self.snapshot_title(&row)?.as_deref());
        let manifest = self.manifest_of(&row, &files);
        self.write_export_zip(&manifest, &name)
    }

    /// Writes `manifest` with its files (in the store) as `<name>.zip` in the export folder.
    pub(crate) fn write_export_zip(
        &self,
        manifest: &Manifest,
        name: &str,
    ) -> Result<String, CoreError> {
        let blobs = self.blobs()?;
        let scratch = blobs.scratch().join(format!("export-{name}.zip"));
        export_zip(&blobs, manifest, &scratch)?;
        let access = self.save_access();
        let dest = format!(
            "{}/{}/{name}.zip",
            access.state().storage_root,
            cfg::EXPORT_DIR
        );
        let result = access.write(
            &dest,
            &mut File::open(&scratch).map_err(|_| CoreError::Io)?,
            0,
        );
        let _ = std::fs::remove_file(&scratch);
        result.map_err(|_| SaveError::WriteFailed)?;
        Ok(dest)
    }

    /// Writes the files of the snapshot `id`, with their folders, under the export folder; the
    /// folder written.
    pub fn export_snapshot_raw(&self, id: i64) -> Result<String, CoreError> {
        let _busy = self.saves_busy();
        let (row, files) = self.snapshot_with_files(id)?;
        let access = self.save_access();
        let name = export_name(&row, self.snapshot_title(&row)?.as_deref());
        let dest = format!("{}/{}/{name}", access.state().storage_root, cfg::EXPORT_DIR);
        export_raw(access.as_ref(), &*self.blobs()?, &dest, &files)?;
        Ok(dest)
    }

    /// The title of the game a snapshot is of, when it is of one.
    fn snapshot_title(&self, row: &SnapshotRow) -> Result<Option<String>, CoreError> {
        match row.game_id {
            Some(id) => Ok(self.db().game(id)?.map(|g| g.title)),
            None => Ok(None),
        }
    }

    /// A snapshot with its files as records.
    fn snapshot_with_files(&self, id: i64) -> Result<(SnapshotRow, Vec<FileRecord>), CoreError> {
        let row = self.db().snapshot(id)?.ok_or(CoreError::NotFound)?;
        let files = self
            .db()
            .snapshot_files(id)?
            .iter()
            .map(record_of)
            .collect();
        Ok((row, files))
    }

    /// The manifest of the export of a snapshot.
    fn manifest_of(&self, row: &SnapshotRow, files: &[FileRecord]) -> Manifest {
        let kind = self
            .location_kind(&row.emulator_id, &row.location_id)
            .map_or("shared", crate::saves::kind_text);
        let mut manifest = Manifest::new(
            &row.emulator_id,
            &row.location_id,
            kind,
            &row.platform_id,
            files,
        );
        manifest.created = now_secs();
        manifest.title = self.snapshot_title(row).ok().flatten();
        manifest
    }

    /// Reads the ZIP at `path` (a file in the app's own folder) into a snapshot of `scope`, or of
    /// the scope its manifest names when `scope` is `None` and the manifest's is a shared one.
    pub fn import_saves_zip(
        &self,
        path: &Path,
        scope: Option<&ScopeRef>,
    ) -> Result<i64, CoreError> {
        let _busy = self.saves_busy();
        let imported = import_zip(&*self.blobs()?, path)?;
        let target = match (scope, &imported.manifest) {
            (Some(s), _) => s.clone(),
            (None, Some(m)) if m.kind == "shared" => ScopeRef {
                emulator: m.emulator.clone(),
                location: m.location.clone(),
                game_id: None,
            },
            _ => return Err(CoreError::InvalidInput),
        };
        self.store_import(&target, &imported)
    }

    /// Reads a file or folder of the app's own storage into a snapshot of `scope`.
    pub fn import_saves_raw(&self, path: &Path, scope: &ScopeRef) -> Result<i64, CoreError> {
        let _busy = self.saves_busy();
        let mut imported = import_raw(&*self.blobs()?, path)?;
        if let Err(e) = self.place_single(scope, &mut imported) {
            self.collect_blobs()?;
            return Err(e);
        }
        self.store_import(scope, &imported)
    }

    /// Gives a single imported file of a per-game scope the place of the file it stands for in
    /// the latest version: the one with its name, else the only one with its extension. Under
    /// any other name a restore would delete the real save and write a file nobody reads.
    fn place_single(&self, scope: &ScopeRef, imported: &mut Imported) -> Result<(), CoreError> {
        let [file] = imported.files.as_mut_slice() else {
            return Ok(());
        };
        if scope.game_id.is_none() {
            return Ok(());
        }
        let db = self.db();
        let rows = db.scope_snapshots(&scope.emulator, &scope.location, scope.game_id)?;
        let Some(last) = rows.first() else {
            return match self.is_nested(scope) {
                true => Err(no_matching_file()),
                false => Ok(()),
            };
        };
        let known: Vec<String> = db
            .snapshot_files(last.id)?
            .into_iter()
            .map(|f| f.path)
            .collect();
        file.path = stand_in(&known, &file.path).ok_or_else(no_matching_file)?;
        Ok(())
    }

    /// Whether the files of a location sit in folders under it, so a bare name is not a place.
    fn is_nested(&self, scope: &ScopeRef) -> bool {
        self.platforms.save_data(&scope.emulator).is_some_and(|d| {
            d.locations
                .iter()
                .filter(|l| l.id == scope.location)
                .any(|l| l.include.iter().any(|p| p.contains('/')))
        })
    }

    /// Stores an import as a snapshot with the reason `import` and applies the retention.
    fn store_import(&self, scope: &ScopeRef, imported: &Imported) -> Result<i64, CoreError> {
        if imported.files.is_empty() {
            self.collect_blobs()?;
            return Err(CoreError::InvalidInput);
        }
        let platform = self.scope_platform(scope)?;
        let id = self.db().add_snapshot(&NewSnapshot {
            emulator_id: scope.emulator.clone(),
            location_id: scope.location.clone(),
            game_id: scope.game_id,
            platform_id: platform,
            created_at: now_secs(),
            reason: Reason::Import.as_str().to_string(),
            label: None,
            digest: import_digest(imported),
            files: imported.files.iter().map(file_row).collect(),
        })?;
        self.prune_scope(&scope.emulator, &scope.location, scope.game_id)?;
        Ok(id)
    }

    /// The console a scope is listed under: its game's, else the location's or the emulator's.
    fn scope_platform(&self, scope: &ScopeRef) -> Result<String, CoreError> {
        let data = self
            .platforms
            .save_data(&scope.emulator)
            .ok_or(CoreError::NotFound)?;
        let loc = data
            .locations
            .iter()
            .find(|l| l.id == scope.location)
            .ok_or(CoreError::NotFound)?;
        if let Some(id) = scope.game_id {
            return Ok(self.db().game(id)?.ok_or(CoreError::NotFound)?.platform_id);
        }
        let emu = self
            .platforms
            .emulator(&scope.emulator)
            .ok_or(CoreError::NotFound)?;
        Ok(loc
            .platforms
            .first()
            .or(emu.platforms.first())
            .cloned()
            .unwrap_or_default())
    }
}

/// The failure of a file that stands for none of the scope's.
fn no_matching_file() -> CoreError {
    CoreError::Saves {
        code: "NO_MATCHING_FILE".into(),
    }
}

/// The path of `known` that a file called `name` stands for: the one of the same name, else the
/// only one of the same extension.
fn stand_in(known: &[String], name: &str) -> Option<String> {
    let file_name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_ascii_lowercase();
    let extension = |p: &str| file_name(p).rsplit_once('.').map(|(_, e)| e.to_string());
    if let Some(same) = known.iter().find(|p| file_name(p) == file_name(name)) {
        return Some(same.clone());
    }
    let wanted = extension(name)?;
    let mut alike = known
        .iter()
        .filter(|p| extension(p).as_ref() == Some(&wanted));
    let only = alike.next()?;
    alike.next().is_none().then(|| only.clone())
}

/// A name for the export of a snapshot, safe as a file name.
fn export_name(row: &SnapshotRow, title: Option<&str>) -> String {
    let raw = match title {
        Some(t) => format!(
            "{}-{}-{t}-{}",
            row.emulator_id, row.location_id, row.created_at
        ),
        None => format!("{}-{}-{}", row.emulator_id, row.location_id, row.created_at),
    };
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
