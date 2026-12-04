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

/// A session of one minute of `game`, long ago.
fn played(d: &Device, game: i64) -> Res {
    d.svc.add_manual_session(game, 1_000_000, 60)?;
    Ok(())
}

#[test]
fn the_library_lists_the_games_with_saves_of_their_own() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    assert!(d.svc.save_library(&pk)?.games.is_empty());
    d.put("RetroArch/saves/Zelda.srm", "zelda")?;
    let cards = d.svc.save_library(&pk)?.games;
    assert_eq!(cards.len(), 1, "Tetris has no save");
    assert_eq!(cards[0].game.id, d.zelda);
    assert!(cards[0].own && !cards[0].shared);
    assert_eq!(cards[0].versions, 0);
    d.svc.snapshot_scope(&d.zelda_saves(), &pk, None)?;
    fs::remove_file(d.storage.join("RetroArch/saves/Zelda.srm"))?;
    let cards = d.svc.save_library(&pk)?.games;
    assert_eq!(cards[0].versions, 1, "the versions keep the card");
    assert!(!cards[0].own);
    Ok(())
}

#[test]
fn a_played_game_behind_a_closed_folder_gets_a_card_that_says_so() -> Res {
    let d = Device::new()?;
    d.put("Games/gc/Mario.iso", "rom")?;
    d.svc.scan(&NoProgress)?;
    let mario = d.svc.games(None)?;
    let mario = mario
        .iter()
        .find(|g| g.title == "Mario")
        .ok_or("no game")?
        .id;
    let closed = AccessState {
        storage_root: d.storage.to_string_lossy().into_owned(),
        all_files: true,
        android_data_direct: false,
        shizuku: ShizukuState::NotInstalled,
    };
    d.svc
        .set_save_access(Arc::new(LocalFs::new("/x").with_state(closed)));
    let pk = vec!["org.dolphinemu.dolphinemu".to_string()];
    assert!(d.svc.save_library(&pk)?.games.is_empty(), "never played");
    played(&d, mario)?;
    let cards = d.svc.save_library(&pk)?.games;
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].blocked.as_deref(), Some("SHIZUKU_NOT_INSTALLED"));
    Ok(())
}

#[test]
fn a_shared_memory_card_gives_a_card_to_the_played_games_of_its_console() -> Res {
    let d = Device::new()?;
    d.put("Games/gc/Mario.iso", "rom")?;
    d.put("Games/gc/Pikmin.iso", "rom")?;
    d.svc.scan(&NoProgress)?;
    d.put(
        "Android/data/org.dolphinemu.dolphinemu/files/GC/USA/Card A.raw",
        "card",
    )?;
    let games = d.svc.games(None)?;
    let mario = games
        .iter()
        .find(|g| g.title == "Mario")
        .ok_or("no game")?
        .id;
    played(&d, mario)?;
    let pk = vec!["org.dolphinemu.dolphinemu".to_string()];
    let cards = d.svc.save_library(&pk)?.games;
    assert_eq!(cards.len(), 1, "Pikmin was never played");
    assert!(cards[0].shared && !cards[0].own);
    assert_eq!(cards[0].blocked, None);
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
    let saves = d.svc.game_saves(d.zelda, &Device::packages())?;
    assert!(saves.scopes.iter().all(|s| s.versions.is_empty()));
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

/// A 3DS image with `id` as the media id of its cartridge header.
fn n3ds_image(id: u64) -> Vec<u8> {
    let mut out = vec![0u8; 0x200];
    out[0x100..0x104].copy_from_slice(b"NCSD");
    out[0x108..0x110].copy_from_slice(&id.to_le_bytes());
    out
}

#[test]
fn a_3ds_game_gets_the_save_of_its_title_and_the_app_folder_alone_is_not_the_emulator() -> Res {
    let d = Device::new()?;
    fs::create_dir_all(d.storage.join("Games/n3ds"))?;
    fs::write(
        d.storage.join("Games/n3ds/Moon.cci"),
        n3ds_image(0x0004_0000_001B_5100),
    )?;
    d.svc.scan(&NoProgress)?;
    let games = d.svc.games(None)?;
    let moon = games
        .iter()
        .find(|g| g.title == "Moon")
        .ok_or("no game")?
        .id;
    let pk = vec!["io.github.lime3ds.android".to_string()];
    d.put(
        "Android/data/io.github.lime3ds.android/files/gpu/x",
        "driver",
    )?;
    played(&d, moon)?;
    let cards = d.svc.save_library(&pk)?.games;
    assert_eq!(cards[0].blocked.as_deref(), Some("FOLDER_NOT_FOUND"));
    let title = "Games/n3ds/Azahar/sdmc/Nintendo 3DS/0/0/title/00040000";
    d.put(&format!("{title}/001b5100/data/00000001/main"), "moon")?;
    d.put(&format!("{title}/00055d00/data/00000001/main"), "other")?;
    d.put("Games/n3ds/Azahar/states/00040000001B5100.01.cst", "state")?;
    // The search that found nothing holds until the launcher comes back from the emulator.
    assert_eq!(d.svc.save_emulators(&pk)?[0].reach, "FOLDER_NOT_FOUND");
    d.svc.saves_files_changed();
    let emulators = d.svc.save_emulators(&pk)?;
    assert_eq!(emulators.len(), 1, "one package, listed once");
    assert_eq!(emulators[0].reach, "READY", "found without choosing it");
    let saves = d.svc.game_saves(moon, &pk)?;
    let files: Vec<&str> = saves
        .scopes
        .iter()
        .flat_map(|s| s.files.iter().map(|f| f.path.as_str()))
        .collect();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files
        .iter()
        .any(|f| f.ends_with("001b5100/data/00000001/main")));
    assert!(d.svc.save_library(&pk)?.games[0].own);
    Ok(())
}

#[test]
fn a_folder_found_by_the_search_is_remembered_and_searched_again_when_it_moves() -> Res {
    let d = Device::new()?;
    let pk = vec!["io.github.lime3ds.android".to_string()];
    d.put("Games/n3ds/Azahar/sdmc/Nintendo 3DS/x", "x")?;
    let base = |d: &Device| -> Result<Option<String>, Box<dyn Error>> {
        Ok(d.svc.save_emulators(&pk)?[0].base.clone())
    };
    let first = d.storage.join("Games/n3ds/Azahar");
    assert_eq!(base(&d)?, Some(first.to_string_lossy().into_owned()));
    let moved = d.storage.join("Emu/Azahar");
    fs::create_dir_all(d.storage.join("Emu"))?;
    fs::rename(&first, &moved)?;
    assert_eq!(base(&d)?, Some(moved.to_string_lossy().into_owned()));
    fs::remove_dir_all(&moved)?;
    assert_eq!(base(&d)?, None);
    Ok(())
}

#[test]
fn the_active_version_is_the_one_the_emulator_holds_now() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    let active = |d: &Device| -> Result<Option<i64>, Box<dyn Error>> {
        let saves = d.svc.game_saves(d.zelda, &pk)?;
        let scope = saves.scopes.iter().find(|s| s.scope == d.zelda_saves());
        Ok(scope.ok_or("no scope")?.active)
    };
    d.put("RetroArch/saves/Zelda.srm", "first")?;
    assert_eq!(active(&d)?, None, "no copy yet");
    let first = d
        .svc
        .snapshot_scope(&d.zelda_saves(), &pk, None)?
        .snapshot_id;
    assert_eq!(active(&d)?, first);
    d.put("RetroArch/saves/Zelda.srm", "the game saved again")?;
    assert_eq!(active(&d)?, None, "the save changed since the copy");
    d.svc.restore_snapshot(first.ok_or("no snapshot")?, &pk)?;
    assert_eq!(active(&d)?, first, "the version restored is the active one");
    Ok(())
}

#[test]
fn a_whole_save_folder_is_not_a_game_that_has_its_own_save_but_can_be_exported() -> Res {
    let d = Device::new()?;
    fs::create_dir_all(d.storage.join("Games/switch"))?;
    fs::write(
        d.storage
            .join("Games/switch/Kart [0100152000022000][v0].nsp"),
        "rom",
    )?;
    fs::write(d.storage.join("Games/switch/Mystery.nsp"), "rom")?;
    d.svc.scan(&NoProgress)?;
    let games = d.svc.games(None)?;
    let id = |t: &str| games.iter().find(|g| g.title.starts_with(t)).map(|g| g.id);
    let (kart, mystery) = (
        id("Kart").ok_or("no kart")?,
        id("Mystery").ok_or("no game")?,
    );
    let pk = vec!["dev.eden.eden_emulator".to_string()];
    let saves = "Eden/nand/user/save/0000000000000000/00";
    d.put(&format!("{saves}/0100152000022000/save.dat"), "kart")?;
    d.put(&format!("{saves}/01006F8002326000/save.dat"), "other")?;
    let eden = d.storage.join("Eden").to_string_lossy().into_owned();
    d.svc.set_save_folder("eden", Some(&eden))?;
    let places = |game: i64| -> Result<Vec<String>, Box<dyn Error>> {
        let got = d.svc.game_saves(game, &pk)?.scopes;
        Ok(got
            .into_iter()
            .filter(|s| !s.files.is_empty())
            .map(|s| s.scope.location)
            .collect())
    };
    assert_eq!(
        places(kart)?,
        ["save"],
        "its own save, not the whole folder"
    );
    assert_eq!(
        places(mystery)?,
        ["all-saves"],
        "no id: only the whole folder has it"
    );
    let card = |game: i64| -> Result<bool, Box<dyn Error>> {
        let cards = d.svc.save_library(&pk)?.games;
        Ok(cards
            .iter()
            .find(|c| c.game.id == game)
            .ok_or("no card")?
            .shared)
    };
    played(&d, mystery)?;
    assert!(!card(kart)?);
    assert!(card(mystery)?);
    let shared = &d.svc.save_emulators(&pk)?[0].shared;
    assert_eq!(
        shared.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        ["all-saves"]
    );
    let zip = d
        .svc
        .export_shared_now("eden", "all-saves", &pk)?
        .ok_or("nothing exported")?;
    assert!(fs::metadata(&zip)?.len() > 0);
    let after = d.svc.game_saves(mystery, &pk)?.scopes;
    assert!(
        after.iter().all(|s| s.versions.is_empty()),
        "exporting leaves no version"
    );
    Ok(())
}

#[test]
fn a_loose_file_imported_for_a_game_takes_the_place_of_the_save_it_stands_for() -> Res {
    let d = Device::new()?;
    let pk = Device::packages();
    d.put("RetroArch/saves/Zelda.srm", "now")?;
    d.svc.snapshot_scope(&d.zelda_saves(), &pk, None)?;
    let loose = d._dir.path().join("old backup.srm");
    fs::write(&loose, "old")?;
    let id = d.svc.import_saves_raw(&loose, &d.zelda_saves())?;
    d.svc.restore_snapshot(id, &pk)?;
    assert_eq!(d.get("RetroArch/saves/Zelda.srm")?, "old");
    let wrong = d._dir.path().join("notes.txt");
    fs::write(&wrong, "x")?;
    assert_eq!(
        d.svc.import_saves_raw(&wrong, &d.zelda_saves()),
        Err(CoreError::Saves {
            code: "NO_MATCHING_FILE".into()
        })
    );
    Ok(())
}
