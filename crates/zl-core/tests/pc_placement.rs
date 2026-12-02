//! Storage folders only Shizuku can write (`docs/spec/pc-games.md` §3.6), end to end without
//! Shizuku: the core classifies the folder, answers with a plan instead of moving anything, and
//! finishes the plan the app hands back. The cases are in `fixtures/pc_games/expected.json`.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;
use zl_core::{CoreError, PcAddOutcome, PcError, PcGameRequest, PcPlacement, Plan, Service};
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Package of DroidDeck, as the database lists it.
const DROIDDECK: &str = "com.droiddeck.launcher";

/// The folder of the shared fixtures.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pc_games")
}

/// The `placement` part of `fixtures/pc_games/expected.json`.
fn cases() -> Result<Value, Box<dyn Error>> {
    let all: Value = serde_json::from_str(&fs::read_to_string(fixtures().join("expected.json"))?)?;
    Ok(all["placement"].clone())
}

/// A text of the fixture.
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, Box<dyn Error>> {
    Ok(value[key].as_str().ok_or(key.to_string())?)
}

/// A service with a games folder and DroidDeck's storage folder set to a place the core cannot
/// write, inside `Android/data`.
struct World {
    /// Keeps the folders alive.
    _dir: TempDir,
    /// The service under test.
    svc: Service,
    /// The games folder.
    games: PathBuf,
    /// The restricted storage folder (it does not exist).
    storage: PathBuf,
    /// The game folder to add (a copy of the fixture).
    source: PathBuf,
}

/// Builds the world with the storage folder at `<volume>/<storage_rel>` of the fixture.
fn world() -> Result<World, Box<dyn Error>> {
    let plan = &cases()?["plan"];
    let dir = tempfile::tempdir()?;
    let games = dir.path().join("Games");
    let source = dir.path().join("Download").join("Super_Meat_Boy");
    fs::create_dir_all(&games)?;
    copy_dir(
        &fixtures().join("folders").join(text(plan, "folder")?),
        &source,
    )?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&games.to_string_lossy(), None)?;
    let storage = Path::new(text(plan, "volume")?).join(text(plan, "storage_rel")?);
    svc.set_pc_storage("droiddeck", Some(&storage.to_string_lossy()))?;
    Ok(World {
        _dir: dir,
        svc,
        games,
        storage,
        source,
    })
}

/// Copies a folder tree.
fn copy_dir(from: &Path, to: &Path) -> Res {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

impl World {
    /// A request to add the folder for `client`.
    fn request(&self, client: &str) -> PcGameRequest {
        PcGameRequest {
            folder: self.source.to_string_lossy().into_owned(),
            client: Some(client.into()),
            ..PcGameRequest::default()
        }
    }

    /// Adds, expecting the plan.
    fn plan(&self, client: &str) -> Result<PcPlacement, Box<dyn Error>> {
        match self.svc.add_pc_game(&self.request(client), &NoProgress)? {
            PcAddOutcome::NeedsPlacement { placement } => Ok(placement),
            other => Err(format!("expected a plan, got {other:?}").into()),
        }
    }

    /// The text of the game file `name` in `windows/`.
    fn game_file(&self, name: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.games.join("windows").join(name))?)
    }
}

/// The classification of the fixture's paths is the rule of the saves: two consecutive segments
/// `Android` and `data` or `obb`, in any case, anywhere in the path.
#[test]
fn paths_are_classified_as_the_saves_do() -> Res {
    let w = world()?;
    for case in cases()?["restricted"].as_array().ok_or("restricted")? {
        let path = text(case, "path")?;
        let want = case["restricted"].as_bool().ok_or("restricted")?;
        assert_eq!(w.svc.pc_path_restricted(path), want, "{path}");
    }
    Ok(())
}

/// A client's storage setting says whether it is restricted, and the default storage of each
/// removable volume comes from the data (DroidDeck has one, GameNative has none).
#[test]
fn clients_report_restriction_and_default_storage() -> Res {
    let w = world()?;
    let clients = w.svc.pc_clients(&[DROIDDECK.to_string()])?;
    assert!(clients[0].storage_restricted);
    assert_eq!(
        clients[0].default_storage.as_deref(),
        Some("Android/data/com.droiddeck.launcher/files/steam")
    );
    w.svc
        .set_pc_storage("droiddeck", Some("/storage/ABCD/PC"))?;
    let clients = w.svc.pc_clients(&[DROIDDECK.to_string()])?;
    assert!(!clients[0].storage_restricted);
    let defaults = &cases()?["default_storage"];
    let volumes: Vec<String> = defaults["volumes"]
        .as_array()
        .ok_or("volumes")?
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    let want: Vec<&str> = defaults["paths"]
        .as_array()
        .ok_or("paths")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(w.svc.pc_default_storages("droiddeck", &volumes), want);
    let without = text(defaults, "without_default")?;
    assert!(w.svc.pc_default_storages(without, &volumes).is_empty());
    assert!(w.svc.pc_default_storages("nobody", &volumes).is_empty());
    for path in &want {
        assert!(w.svc.pc_path_restricted(path), "the default is restricted");
    }
    Ok(())
}

/// A restricted storage folder the core cannot write turns the add into a plan: where the folder
/// is, where it goes, move or copy; nothing is moved or written and no game appears.
#[test]
fn a_restricted_storage_gives_a_plan_and_changes_nothing() -> Res {
    let w = world()?;
    let plan = &cases()?["plan"];
    let got = w.plan("droiddeck")?;
    assert_eq!(
        got,
        PcPlacement {
            client: "droiddeck".into(),
            title: text(plan, "title")?.into(),
            source: w.source.clone(),
            target: w.storage.join("Super_Meat_Boy"),
            exe_relative: text(plan, "exe_relative")?.into(),
            copy_instead: false,
        }
    );
    assert!(w.source.join("Game.exe").is_file(), "the folder stays");
    assert!(!w.games.join("windows").exists(), "no game file yet");
    assert!(w.svc.games(Some("windows"))?.is_empty());
    w.svc.set_pc_copy_instead_of_move(true)?;
    assert!(
        w.plan("droiddeck")?.copy_instead,
        "the copy setting travels"
    );
    Ok(())
}

/// The plan finished after the app placed the folder writes the game file of the fixture, adds
/// the game, launches DroidDeck on the placed exe, and is refused the second time.
#[test]
fn finishing_the_plan_writes_the_game_and_a_second_add_is_refused() -> Res {
    let w = world()?;
    let plan = &cases()?["plan"];
    let placement = w.plan("droiddeck")?;
    let PcAddOutcome::Added { game_id } = w.svc.finish_pc_placement(&placement, &NoProgress)?
    else {
        return Err("expected a game".into());
    };
    let target = placement.target.to_string_lossy().into_owned();
    let lines: Vec<String> = plan["lines"]
        .as_array()
        .ok_or("lines")?
        .iter()
        .filter_map(|l| l.as_str().map(|l| l.replace("{target}", &target)))
        .collect();
    assert_eq!(
        w.game_file(text(plan, "game_file")?)?,
        format!("{}\n", lines.join("\n"))
    );
    let listed = w.svc.games(Some("windows"))?;
    assert_eq!(listed.iter().map(|g| g.id).collect::<Vec<_>>(), [game_id]);
    let Plan::Launch { intent, .. } = w.svc.plan_launch(game_id, &[DROIDDECK.to_string()])? else {
        return Err("expected a launch".into());
    };
    assert_eq!(intent.data, Some(format!("file://{target}/Game.exe")));
    let again = w.svc.finish_pc_placement(&placement, &NoProgress)?;
    assert_eq!(
        again,
        PcAddOutcome::Refused {
            error: PcError::AlreadyAdded { game_id }
        }
    );
    let add = w.svc.add_pc_game(&w.request("droiddeck"), &NoProgress)?;
    assert_eq!(
        add,
        PcAddOutcome::Refused {
            error: PcError::AlreadyAdded { game_id }
        },
        "the same folder is refused before a second plan"
    );
    Ok(())
}

/// A plan that does not match the settings is refused as invalid input and writes nothing: a
/// target outside the storage folder, an exe that climbs out, a client that is not a scanned
/// folder one, an unknown client, a storage folder that is not restricted.
#[test]
fn a_tampered_plan_is_refused() -> Res {
    let w = world()?;
    let good = w.plan("droiddeck")?;
    let bad = [
        PcPlacement {
            target: PathBuf::from("/elsewhere/Super_Meat_Boy"),
            ..good.clone()
        },
        PcPlacement {
            target: w.storage.join("a").join("b"),
            ..good.clone()
        },
        PcPlacement {
            exe_relative: "../Game.exe".into(),
            ..good.clone()
        },
        PcPlacement {
            exe_relative: "/Game.exe".into(),
            ..good.clone()
        },
        PcPlacement {
            exe_relative: String::new(),
            ..good.clone()
        },
        PcPlacement {
            client: "gamenative".into(),
            ..good.clone()
        },
        PcPlacement {
            client: "nobody".into(),
            ..good.clone()
        },
        PcPlacement {
            title: "///".into(),
            ..good.clone()
        },
    ];
    for plan in bad {
        assert_eq!(
            w.svc.finish_pc_placement(&plan, &NoProgress),
            Err(CoreError::InvalidInput),
            "{plan:?}"
        );
    }
    w.svc
        .set_pc_storage("droiddeck", Some("/storage/ABCD/PC Games"))?;
    let moved = PcPlacement {
        target: PathBuf::from("/storage/ABCD/PC Games/Super_Meat_Boy"),
        ..good
    };
    assert_eq!(
        w.svc.finish_pc_placement(&moved, &NoProgress),
        Err(CoreError::InvalidInput),
        "a plan only exists for a restricted storage folder"
    );
    assert!(!w.games.join("windows").exists(), "nothing was written");
    Ok(())
}

/// Only a client that needs nothing but the folder gets a plan: GameNative writes an id file in
/// the folder, which the core cannot do there, so it is `storage_unreachable`.
#[test]
fn clients_that_need_more_than_the_folder_are_unreachable() -> Res {
    let w = world()?;
    w.svc
        .set_pc_storage("gamenative", Some(&w.storage.to_string_lossy()))?;
    let outcome = w.svc.add_pc_game(&w.request("gamenative"), &NoProgress)?;
    assert_eq!(
        outcome,
        PcAddOutcome::Refused {
            error: PcError::StorageUnreachable
        }
    );
    assert!(w.source.join("Game.exe").is_file());
    Ok(())
}

/// A restricted folder the core can write itself (Android 10 and before, with all-files access)
/// is used directly: no plan, the folder is moved as for any storage folder.
#[test]
fn a_restricted_folder_the_core_can_write_is_used_directly() -> Res {
    let w = world()?;
    let open = w
        .games
        .parent()
        .ok_or("parent")?
        .join("Android/data/com.droiddeck.launcher/files/steam");
    fs::create_dir_all(&open)?;
    w.svc
        .set_pc_storage("droiddeck", Some(&open.to_string_lossy()))?;
    let outcome = w.svc.add_pc_game(&w.request("droiddeck"), &NoProgress)?;
    assert!(matches!(outcome, PcAddOutcome::Added { .. }), "{outcome:?}");
    assert!(open.join("Super_Meat_Boy/Game.exe").is_file());
    assert!(!w.source.exists(), "moved");
    Ok(())
}
