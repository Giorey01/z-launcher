//! The saves vault through the service: finding a game's saves, snapshots, safe restore,
//! retention, unreachable emulators, import and export.

use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use zl_config::saves as cfg;
use zl_core::{AccessState, CoreError, ScopeRef, Service, ShizukuState};
use zl_library::NoProgress;
use zl_saves::LocalFs;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// RetroArch's package, as the database lists it.
const RETROARCH: &str = "com.retroarch.aarch64";

/// A device: a storage root with RetroArch's folders, a library with one SNES and one Game Boy game.
struct Device {
    /// Keeps the folders alive.
    _dir: tempfile::TempDir,
    /// The shared storage.
    storage: PathBuf,
    /// The service.
    svc: Service,
    /// Id of "Zelda".
    zelda: i64,
    /// Id of "Tetris".
    tetris: i64,
}

impl Device {
    /// Builds the device.
    fn new() -> Result<Device, Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let storage = dir.path().join("sdcard");
        let roms = storage.join("Games");
        fs::create_dir_all(roms.join("snes"))?;
        fs::create_dir_all(roms.join("gb"))?;
        fs::write(roms.join("snes/Zelda.sfc"), b"rom")?;
        fs::write(roms.join("gb/Tetris.gb"), b"rom")?;
        let svc = Service::open(&dir.path().join("data"))?;
        svc.set_save_access(Arc::new(LocalFs::new(&storage.to_string_lossy())));
        svc.add_root(&roms.to_string_lossy(), None)?;
        svc.scan(&NoProgress)?;
        let id = |title: &str| -> Result<i64, Box<dyn Error>> {
            let all = svc.games(None)?;
            Ok(all.iter().find(|g| g.title == title).ok_or("no game")?.id)
        };
        let (zelda, tetris) = (id("Zelda")?, id("Tetris")?);
        Ok(Device {
            _dir: dir,
            storage,
            svc,
            zelda,
            tetris,
        })
    }

    /// Writes a file under the storage.
    fn put(&self, rel: &str, data: &str) -> Res {
        let path = self.storage.join(rel);
        fs::create_dir_all(path.parent().ok_or("no parent")?)?;
        fs::write(path, data)?;
        Ok(())
    }

    /// Reads a file under the storage.
    fn get(&self, rel: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.storage.join(rel))?)
    }

    /// The installed packages: RetroArch only.
    fn packages() -> Vec<String> {
        vec![RETROARCH.to_string()]
    }

    /// The scope of Zelda's saves in RetroArch.
    fn zelda_saves(&self) -> ScopeRef {
        ScopeRef {
            emulator: "retroarch".into(),
            location: "saves".into(),
            game_id: Some(self.zelda),
        }
    }
}

#[test]
fn a_game_gets_its_saves_and_only_its_own() -> Res {
    let d = Device::new()?;
    d.put("RetroArch/saves/Zelda.srm", "zelda")?;
    d.put("RetroArch/saves/Tetris.srm", "tetris")?;
    d.put("RetroArch/states/Zelda.state1", "state")?;
    let saves = d.svc.game_saves(d.zelda, &Device::packages())?;
    assert_eq!(saves.emulators.len(), 1);
    assert_eq!(saves.emulators[0].reach, "READY");
    let by_location = |id: &str| saves.scopes.iter().find(|s| s.scope.location == id);
    let files = &by_location("saves").ok_or("no saves scope")?.files;
    assert_eq!(
        files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
        vec!["Zelda.srm"]
    );
    assert_eq!(
        by_location("states").ok_or("no states scope")?.files.len(),
        1
    );
    Ok(())
}

#[test]
fn snapshots_version_the_save_and_an_unchanged_save_makes_no_new_one() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    d.put("RetroArch/saves/Zelda.srm", "one")?;
    let first = d.svc.snapshot_scope(&d.zelda_saves(), &pk, Some("start"))?;
    assert_eq!(first.status, "CREATED");
    assert_eq!(
        d.svc.snapshot_scope(&d.zelda_saves(), &pk, None)?.status,
        "UNCHANGED"
    );
    d.put("RetroArch/saves/Zelda.srm", "two")?;
    assert_eq!(
        d.svc.snapshot_scope(&d.zelda_saves(), &pk, None)?.status,
        "CREATED"
    );
    let scope = d
        .svc
        .game_saves(d.zelda, &pk)?
        .scopes
        .into_iter()
        .find(|s| s.scope.location == "saves")
        .ok_or("no scope")?;
    assert_eq!(scope.versions.len(), 2);
    assert_eq!(scope.versions[1].label.as_deref(), Some("start"));
    assert_eq!(scope.versions[0].reason, "manual");
    Ok(())
}

#[test]
fn an_empty_scope_has_nothing_to_snapshot_and_a_missing_folder_is_told() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    let missing = d.svc.snapshot_scope(&d.zelda_saves(), &pk, None);
    assert_eq!(
        missing,
        Err(CoreError::Saves {
            code: "FOLDER_NOT_FOUND".into()
        })
    );
    fs::create_dir_all(d.storage.join("RetroArch/saves"))?;
    let out = d.svc.snapshot_scope(&d.zelda_saves(), &pk, None)?;
    assert_eq!(out.status, "EMPTY");
    Ok(())
}

#[test]
fn restore_copies_the_current_state_first_then_brings_back_the_old_one() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    d.put("RetroArch/saves/Zelda.srm", "good")?;
    let first = d
        .svc
        .snapshot_scope(&d.zelda_saves(), &pk, None)?
        .snapshot_id
        .ok_or("no id")?;
    d.put("RetroArch/saves/Zelda.srm", "ruined by a bad save")?;
    d.put("RetroArch/saves/Zelda.rtc", "extra")?;
    let report = d.svc.restore_snapshot(first, &pk)?;
    assert_eq!(d.get("RetroArch/saves/Zelda.srm")?, "good");
    assert!(
        !d.storage.join("RetroArch/saves/Zelda.rtc").exists(),
        "a per-game restore leaves the scope as it was"
    );
    let safety = report.safety_snapshot.ok_or("no safety copy")?;
    let scope = d
        .svc
        .game_saves(d.zelda, &pk)?
        .scopes
        .into_iter()
        .find(|s| s.scope.location == "saves")
        .ok_or("no scope")?;
    let copy = scope
        .versions
        .iter()
        .find(|v| v.id == safety)
        .ok_or("copy not listed")?;
    assert_eq!(copy.reason, "before_restore");
    // Going back through the safety copy brings the ruined state back too.
    d.svc.restore_snapshot(safety, &pk)?;
    assert_eq!(d.get("RetroArch/saves/Zelda.srm")?, "ruined by a bad save");
    assert_eq!(d.get("RetroArch/saves/Zelda.rtc")?, "extra");
    Ok(())
}

#[test]
fn a_corrupt_blob_stops_the_restore_before_anything_is_written() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    d.put("RetroArch/saves/Zelda.srm", "good")?;
    let id = d
        .svc
        .snapshot_scope(&d.zelda_saves(), &pk, None)?
        .snapshot_id
        .ok_or("no id")?;
    d.put("RetroArch/saves/Zelda.srm", "newer")?;
    let blobs: Vec<PathBuf> = walk(
        &d._dir
            .path()
            .join("data")
            .join(cfg::STORE_DIR)
            .join("blobs"),
    )?;
    assert_eq!(blobs.len(), 1);
    fs::write(&blobs[0], "tampered")?;
    let err = d.svc.restore_snapshot(id, &pk);
    assert_eq!(
        err,
        Err(CoreError::Saves {
            code: "BLOB_CORRUPT".into()
        })
    );
    assert_eq!(d.get("RetroArch/saves/Zelda.srm")?, "newer");
    let scope = d
        .svc
        .game_saves(d.zelda, &pk)?
        .scopes
        .into_iter()
        .find(|s| s.scope.location == "saves")
        .ok_or("no scope")?;
    assert_eq!(scope.versions.len(), 1, "no safety copy was made");
    Ok(())
}

/// Every file under `dir`.
fn walk(dir: &std::path::Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut out = Vec::new();
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.is_dir() {
            out.extend(walk(&path)?);
        } else {
            out.push(path);
        }
    }
    Ok(out)
}

#[test]
fn the_end_of_a_game_snapshots_its_scopes_and_the_setting_turns_it_off() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    d.put("RetroArch/saves/Zelda.srm", "one")?;
    let outcomes = d.svc.snapshot_after_game(d.zelda, &pk)?;
    let created: Vec<&str> = outcomes
        .iter()
        .filter(|o| o.status == "CREATED")
        .map(|o| o.scope.location.as_str())
        .collect();
    assert_eq!(created, vec!["saves"]);
    assert!(outcomes
        .iter()
        .any(|o| o.scope.location == "states" && o.status == "EMPTY"));
    let again = d.svc.snapshot_after_game(d.zelda, &pk)?;
    assert!(
        again.iter().all(|o| o.status != "CREATED"),
        "nothing changed"
    );
    d.svc.set_saves_auto_snapshot(false)?;
    d.put("RetroArch/saves/Zelda.srm", "two")?;
    assert!(d.svc.snapshot_after_game(d.zelda, &pk)?.is_empty());
    d.svc.set_saves_auto_snapshot(true)?;
    let on = d.svc.snapshot_after_game(d.zelda, &pk)?;
    let scope = d
        .svc
        .game_saves(d.zelda, &pk)?
        .scopes
        .into_iter()
        .find(|s| s.scope.location == "saves")
        .ok_or("no scope")?;
    assert!(on.iter().any(|o| o.status == "CREATED"));
    assert_eq!(scope.versions[0].reason, "session_end");
    Ok(())
}

#[test]
fn old_automatic_snapshots_are_pruned_with_their_blobs_but_a_pinned_one_stays() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    let mut first = None;
    for n in 0..(cfg::KEEP_SESSION_END + 3) {
        d.put("RetroArch/saves/Zelda.srm", &format!("version {n}"))?;
        d.svc.snapshot_after_game(d.zelda, &pk)?;
        if n == 0 {
            let scope = d
                .svc
                .game_saves(d.zelda, &pk)?
                .scopes
                .into_iter()
                .find(|s| s.scope.location == "saves")
                .ok_or("no scope")?;
            first = Some(scope.versions[0].id);
            d.svc.pin_snapshot(scope.versions[0].id, true)?;
        }
    }
    let scope = d
        .svc
        .game_saves(d.zelda, &pk)?
        .scopes
        .into_iter()
        .find(|s| s.scope.location == "saves")
        .ok_or("no scope")?;
    let first = first.ok_or("no first")?;
    assert_eq!(
        scope.versions.len(),
        cfg::KEEP_SESSION_END + 1,
        "the pinned one is not counted"
    );
    assert!(scope.versions.iter().any(|v| v.id == first && v.pinned));
    let blobs = walk(
        &d._dir
            .path()
            .join("data")
            .join(cfg::STORE_DIR)
            .join("blobs"),
    )?;
    assert_eq!(
        blobs.len(),
        cfg::KEEP_SESSION_END + 1,
        "one blob per version kept, none for the pruned ones"
    );
    d.svc.delete_snapshot(first)?;
    let blobs = walk(
        &d._dir
            .path()
            .join("data")
            .join(cfg::STORE_DIR)
            .join("blobs"),
    )?;
    assert_eq!(blobs.len(), cfg::KEEP_SESSION_END);
    Ok(())
}

#[test]
fn an_emulator_in_android_data_is_not_reachable_without_shizuku() -> Res {
    let d = Device::new()?;
    d.put(
        "Android/data/org.dolphinemu.dolphinemu/files/GC/USA/Card A.raw",
        "card",
    )?;
    let gc = d.storage.join("Games/gc");
    fs::create_dir_all(&gc)?;
    fs::write(gc.join("Melee.iso"), b"rom")?;
    d.svc.scan(&NoProgress)?;
    let melee = d.svc.games(Some("gc"))?.first().ok_or("no gc game")?.id;
    let pk = vec!["org.dolphinemu.dolphinemu".to_string()];
    let state = |shizuku| AccessState {
        storage_root: d.storage.to_string_lossy().into_owned(),
        all_files: true,
        android_data_direct: false,
        shizuku,
    };
    d.svc.set_save_access(Arc::new(
        LocalFs::new("/x").with_state(state(ShizukuState::NotRunning)),
    ));
    let saves = d.svc.game_saves(melee, &pk)?;
    assert_eq!(saves.emulators[0].reach, "SHIZUKU_NOT_RUNNING");
    let blocked = saves
        .scopes
        .iter()
        .find(|s| s.scope.location == "gc")
        .ok_or("no gc scope listed")?;
    assert_eq!(blocked.unreachable.as_deref(), Some("SHIZUKU_NOT_RUNNING"));
    let scope = ScopeRef {
        emulator: "dolphin".into(),
        location: "gc".into(),
        game_id: None,
    };
    assert_eq!(
        d.svc.snapshot_scope(&scope, &pk, None),
        Err(CoreError::Saves {
            code: "SHIZUKU_NOT_RUNNING".into()
        })
    );
    d.svc.set_save_access(Arc::new(
        LocalFs::new("/x").with_state(state(ShizukuState::Ready)),
    ));
    assert_eq!(d.svc.snapshot_scope(&scope, &pk, None)?.status, "CREATED");
    Ok(())
}

#[test]
fn the_vault_lists_scopes_by_console_and_keeps_versions_of_what_is_out_of_reach() -> Res {
    let d = Device::new()?;
    let pk = vec!["org.dolphinemu.dolphinemu".to_string()];
    d.put(
        "Android/data/org.dolphinemu.dolphinemu/files/GC/USA/Card A.raw",
        "card",
    )?;
    let scope = ScopeRef {
        emulator: "dolphin".into(),
        location: "gc".into(),
        game_id: None,
    };
    d.svc.snapshot_scope(&scope, &pk, None)?;
    let vault = d.svc.vault(&pk)?;
    let gc = vault
        .consoles
        .iter()
        .find(|c| c.platform == "gc")
        .ok_or("no gc console")?;
    assert_eq!(gc.scopes[0].files.len(), 1);
    assert_eq!(gc.scopes[0].versions.len(), 1);
    let closed = AccessState {
        storage_root: d.storage.to_string_lossy().into_owned(),
        all_files: true,
        android_data_direct: false,
        shizuku: ShizukuState::NotInstalled,
    };
    d.svc
        .set_save_access(Arc::new(LocalFs::new("/x").with_state(closed)));
    let vault = d.svc.vault(&pk)?;
    let gc = vault
        .consoles
        .iter()
        .find(|c| c.platform == "gc")
        .ok_or("gc vanished")?;
    assert_eq!(gc.scopes[0].versions.len(), 1, "the versions stay");
    assert_eq!(
        gc.scopes[0].unreachable.as_deref(),
        Some("SHIZUKU_NOT_INSTALLED")
    );
    assert_eq!(vault.emulators[0].reach, "SHIZUKU_NOT_INSTALLED");
    Ok(())
}

#[test]
fn a_zip_exported_from_one_scope_imports_into_another_and_restores() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    d.put("RetroArch/saves/Zelda.srm", "zelda save")?;
    let id = d
        .svc
        .snapshot_scope(&d.zelda_saves(), &pk, None)?
        .snapshot_id
        .ok_or("no id")?;
    let zip = d.svc.export_snapshot_zip(id)?;
    assert!(
        zip.contains(cfg::EXPORT_DIR) && zip.ends_with(".zip"),
        "{zip}"
    );
    assert!(PathBuf::from(&zip).is_file());
    let raw = d.svc.export_snapshot_raw(id)?;
    assert_eq!(
        fs::read_to_string(PathBuf::from(&raw).join("Zelda.srm"))?,
        "zelda save"
    );
    // Into the same file name of another game: the scope decides where it belongs.
    let other = ScopeRef {
        emulator: "retroarch".into(),
        location: "saves".into(),
        game_id: Some(d.tetris),
    };
    let imported = d.svc.import_saves_zip(&PathBuf::from(&zip), Some(&other))?;
    let tetris = d
        .svc
        .game_saves(d.tetris, &pk)?
        .scopes
        .into_iter()
        .find(|s| s.scope.location == "saves")
        .ok_or("no scope")?;
    assert_eq!(tetris.versions[0].id, imported);
    assert_eq!(tetris.versions[0].reason, "import");
    // A per-game zip has no scope of its own to go to.
    assert_eq!(
        d.svc.import_saves_zip(&PathBuf::from(&zip), None),
        Err(CoreError::InvalidInput)
    );
    // Raw import of a single file.
    let loose = d._dir.path().join("loose.srm");
    fs::write(&loose, "loose")?;
    let raw_id = d.svc.import_saves_raw(&loose, &d.zelda_saves())?;
    assert!(raw_id > imported);
    Ok(())
}

#[test]
fn a_hostile_zip_is_refused_and_leaves_no_snapshot() -> Res {
    let d = Device::new()?;
    let bad = d._dir.path().join("bad.zip");
    fs::write(&bad, b"not a zip at all")?;
    let err = d.svc.import_saves_zip(&bad, Some(&d.zelda_saves()));
    assert_eq!(
        err,
        Err(CoreError::Saves {
            code: "NOT_A_SAVES_ZIP".into()
        })
    );
    let scope = d.svc.vault(&Device::packages())?;
    assert!(scope
        .consoles
        .iter()
        .all(|c| c.scopes.iter().all(|s| s.versions.is_empty())));
    Ok(())
}

#[test]
fn the_folder_the_user_chose_is_used_and_can_be_removed() -> Res {
    let d = Device::new()?;
    let pk = vec!["org.ppsspp.ppssppgold".to_string()];
    assert_eq!(d.svc.save_emulators(&pk)?[0].reach, "FOLDER_NOT_FOUND");
    d.put("MyPsp/SAVEDATA/ULUS10041/DATA.BIN", "x")?;
    d.svc
        .set_save_folder("ppsspp", Some(&d.storage.join("MyPsp").to_string_lossy()))?;
    let found = d.svc.save_emulators(&pk)?;
    assert_eq!(
        (found[0].reach.as_str(), found[0].user_folder),
        ("READY", true)
    );
    d.svc.set_save_folder("ppsspp", None)?;
    assert_eq!(d.svc.save_emulators(&pk)?[0].reach, "FOLDER_NOT_FOUND");
    assert_eq!(
        d.svc.set_save_folder("nobody", Some("/x")),
        Err(CoreError::NotFound)
    );
    Ok(())
}

#[test]
fn the_shared_fixture_layout_gives_each_game_exactly_its_files() -> Res {
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/layout.json"
    ))?;
    let fixture: serde_json::Value = serde_json::from_str(&text)?;
    let strings = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let dir = tempfile::tempdir()?;
    let storage = dir.path().join("sdcard");
    for rom in strings(&fixture["roms"])
        .iter()
        .chain(strings(&fixture["files"]).iter())
    {
        let path = storage.join(rom);
        fs::create_dir_all(path.parent().ok_or("no parent")?)?;
        fs::write(path, rom)?;
    }
    let svc = Service::open(&dir.path().join("data"))?;
    svc.set_save_access(Arc::new(LocalFs::new(&storage.to_string_lossy())));
    svc.add_root(&storage.join("Games").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let packages = strings(&fixture["packages"]);
    for case in fixture["cases"].as_array().ok_or("no cases")? {
        let rom = case["game"].as_str().ok_or("no game")?;
        let game = svc
            .games(None)?
            .into_iter()
            .find(|g| g.title == rom)
            .ok_or("game not in the library")?;
        let saves = svc.game_saves(game.id, &packages)?;
        for (location, expected) in case["scopes"].as_object().ok_or("no scopes")? {
            let scope = saves
                .scopes
                .iter()
                .find(|s| &s.scope.location == location)
                .ok_or("scope missing")?;
            let found: Vec<String> = scope.files.iter().map(|f| f.path.clone()).collect();
            assert_eq!(found, strings(expected), "{rom} / {location}");
        }
    }
    Ok(())
}
