//! PC games from an exe end to end (`docs/spec/pc-games.md`): examination of the folders of
//! `fixtures/pc_games`, moving or copying the folder into the client's storage, the game file in
//! `windows/`, the refusals, and the launch plan of the game that comes out.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;
use zl_core::{examine_folder, CoreError, PcAddOutcome, PcError, PcGameRequest, Plan, Service};
use zl_library::NoProgress;
use zl_platforms::{ProfileRef, ResolvedBy};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Package of DroidDeck, as the database lists it.
const DROIDDECK: &str = "com.droiddeck.launcher";
/// Package of GameNative, as the database lists it.
const GAMENATIVE: &str = "app.gamenative";

/// The folder of the shared fixtures.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pc_games")
}

/// The expectations of `fixtures/pc_games/expected.json`.
fn expected() -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&fs::read_to_string(
        fixtures().join("expected.json"),
    )?)?)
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

/// A service with a games folder and DroidDeck's storage folder set; `downloads` holds copies of
/// the fixture folders (so the tests may move them).
struct World {
    /// Keeps the folders alive.
    _dir: TempDir,
    /// The service under test.
    svc: Service,
    /// The games folder.
    games: PathBuf,
    /// DroidDeck's games storage folder.
    storage: PathBuf,
    /// Where the fixture folders are copied to.
    downloads: PathBuf,
}

/// Builds the world.
fn world() -> Result<World, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let games = dir.path().join("Games");
    let storage = dir.path().join("PC Games");
    let downloads = dir.path().join("Download");
    for d in [&games, &storage, &downloads] {
        fs::create_dir_all(d)?;
    }
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&games.to_string_lossy(), None)?;
    svc.set_pc_storage("droiddeck", Some(&storage.to_string_lossy()))?;
    Ok(World {
        _dir: dir,
        svc,
        games,
        storage,
        downloads,
    })
}

impl World {
    /// Copies the fixture folder `case` (`single/Super_Meat_Boy`) into the downloads and returns
    /// its new path.
    fn download(&self, case: &str) -> Result<PathBuf, Box<dyn Error>> {
        let name = Path::new(case).file_name().ok_or("no name")?;
        let to = self.downloads.join(name);
        copy_dir(&fixtures().join("folders").join(case), &to)?;
        Ok(to)
    }

    /// A request for DroidDeck.
    fn request(&self, folder: &Path) -> PcGameRequest {
        PcGameRequest {
            folder: folder.to_string_lossy().into_owned(),
            client: Some("droiddeck".into()),
            ..PcGameRequest::default()
        }
    }

    /// Adds, expecting a game.
    fn add(&self, request: &PcGameRequest) -> Result<i64, Box<dyn Error>> {
        match self.svc.add_pc_game(request, &NoProgress)? {
            PcAddOutcome::Added { game_id } => Ok(game_id),
            PcAddOutcome::Refused { error } => Err(format!("refused: {}", error.code()).into()),
            PcAddOutcome::NeedsPlacement { .. } => Err("needs a placement".into()),
        }
    }

    /// Adds, expecting a refusal.
    fn refused(&self, request: &PcGameRequest) -> Result<PcError, Box<dyn Error>> {
        match self.svc.add_pc_game(request, &NoProgress)? {
            PcAddOutcome::Refused { error } => Ok(error),
            PcAddOutcome::Added { .. } => Err("a game was added".into()),
            PcAddOutcome::NeedsPlacement { .. } => Err("needs a placement".into()),
        }
    }

    /// The text of the game file `name` in `windows/`.
    fn game_file(&self, name: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.games.join("windows").join(name))?)
    }
}

/// Package list of a device that has the given packages.
fn pkgs(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Every folder of the fixtures is examined as `expected.json` says: the candidates with their
/// bitness, the cleaned title, and the code when there is not exactly one exe.
#[test]
fn folders_are_examined_as_the_fixture_says() -> Res {
    for case in expected()?["examine"].as_array().ok_or("examine")? {
        let name = case["folder"].as_str().ok_or("folder")?;
        let folder = fixtures().join("folders").join(name);
        let (found, code) = match examine_folder(&folder) {
            Ok(exam) => (exam.executables, None),
            Err(e) => (Vec::new(), Some(e.code())),
        };
        let expected_code = case["code"].as_str();
        // The examination reports ambiguity through the add pipeline, not on its own.
        let expected_code = expected_code.filter(|c| *c != "ambiguous_executable");
        assert_eq!(code, expected_code, "{name}");
        let wanted = case["executables"].as_array().ok_or("executables")?;
        let seen: Vec<(String, u64, String)> = found
            .iter()
            .map(|e| {
                (
                    e.relative.clone(),
                    u64::from(e.pe.bits),
                    e.pe.machine.as_str().into(),
                )
            })
            .collect();
        let wanted: Vec<(String, u64, String)> = wanted
            .iter()
            .map(|e| {
                (
                    e["relative"].as_str().unwrap_or_default().to_string(),
                    e["bits"].as_u64().unwrap_or_default(),
                    e["machine"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        assert_eq!(seen, wanted, "{name}");
    }
    Ok(())
}

/// The folder moves into the storage, the game file has the two lines, the game is in the
/// library and its plan is DroidDeck's exe profile with the exe as a file URI, whatever else is
/// installed and even over the platform default.
#[test]
fn a_game_is_moved_written_and_launched_with_droiddeck() -> Res {
    let w = world()?;
    let source = w.download("single/Super_Meat_Boy")?;
    let id = w.add(&w.request(&source))?;
    assert!(!source.exists(), "moved, not copied");
    let exe = w.storage.join("Super_Meat_Boy/Game.exe");
    assert!(exe.is_file());
    assert_eq!(
        w.game_file("Super Meat Boy.localgameid")?,
        format!("[exe] {}\n[pc_client] droiddeck\n", exe.display())
    );
    let listed = w.svc.games(Some("windows"))?;
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].id, listed[0].display_title.as_str()),
        (id, "Super Meat Boy")
    );

    let packages = pkgs(&[DROIDDECK, GAMENATIVE]);
    let gamenative = ProfileRef::new("gamenative", "gamenative-custom-game", None);
    w.svc.set_platform_default("windows", Some(&gamenative))?;
    let Plan::Launch {
        intent,
        profile,
        by,
    } = w.svc.plan_launch(id, &packages)?
    else {
        return Err("expected a launch".into());
    };
    let want = &expected()?["launch"];
    assert_eq!(
        profile.emulator,
        want["emulator"].as_str().ok_or("emulator")?
    );
    assert_eq!(profile.profile, want["profile"].as_str().ok_or("profile")?);
    assert_eq!(
        by,
        ResolvedBy::PcClient,
        "the game's client beats the platform default"
    );
    assert_eq!(intent.action.as_deref(), want["action"].as_str());
    assert_eq!(intent.package, DROIDDECK);
    assert_eq!(
        intent.data,
        Some(format!(
            "file://{}",
            exe.to_string_lossy().replace(' ', "%20")
        ))
    );
    Ok(())
}

/// A game override wins over the client in the tag, and a client that is not installed is
/// skipped for the usual order. GameNative's profile needs a `localgameid` the game does not
/// have, so reaching it shows up as the structured `missing_tag` error: that is how the test
/// sees which profile was picked.
#[test]
fn the_override_wins_and_a_missing_client_falls_back() -> Res {
    let w = world()?;
    let id = w.add(&w.request(&w.download("single/Super_Meat_Boy")?))?;
    let gamenative = ProfileRef::new("gamenative", "gamenative-custom-game", None);
    let missing_tag = Err(CoreError::Launch {
        code: "missing_tag".into(),
        detail: "localgameid".into(),
    });
    let both = pkgs(&[DROIDDECK, GAMENATIVE]);
    assert!(matches!(
        w.svc.plan_launch(id, &both)?,
        Plan::Launch {
            by: ResolvedBy::PcClient,
            ..
        }
    ));
    w.svc.set_game_emulator(id, Some(&gamenative))?;
    assert_eq!(
        w.svc.plan_launch(id, &both),
        missing_tag,
        "the override is tried first"
    );
    w.svc.set_game_emulator(id, None)?;
    w.svc.set_platform_default("windows", Some(&gamenative))?;
    let only_gamenative = pkgs(&[GAMENATIVE]);
    assert_eq!(
        w.svc.plan_launch(id, &only_gamenative),
        missing_tag,
        "DroidDeck is not installed: the platform default applies"
    );
    Ok(())
}

/// A folder that already is an immediate sub-folder of the storage is left where it is; the same
/// exe is then `already_added`.
#[test]
fn a_folder_in_place_is_not_touched_and_a_second_add_is_refused() -> Res {
    let w = world()?;
    let case = &expected()?["add"][0];
    let place = w.storage.join("Super_Meat_Boy");
    copy_dir(&fixtures().join("folders/single/Super_Meat_Boy"), &place)?;
    let id = w.add(&w.request(&place))?;
    let tag = case["exe_in_tag"].as_str().ok_or("exe_in_tag")?;
    let tag = tag.replace("{storage}", &w.storage.to_string_lossy());
    let file = case["game_file"].as_str().ok_or("game_file")?;
    assert_eq!(
        w.game_file(file)?,
        format!("[exe] {tag}\n[pc_client] droiddeck\n")
    );
    assert!(
        place.join("unins000.exe").is_file(),
        "nothing was moved or removed"
    );
    let again = w.refused(&w.request(&place))?;
    assert_eq!(again, PcError::AlreadyAdded { game_id: id });
    assert_eq!(again.code(), "already_added");
    assert_eq!(w.svc.games(Some("windows"))?.len(), 1);
    Ok(())
}

/// With "copy instead of move" the original stays and the copy is in the storage, in a nested
/// exe folder with a title given by the caller; adding the same source again is refused and does
/// not touch the copy.
#[test]
fn copy_instead_of_move_keeps_the_original() -> Res {
    let w = world()?;
    w.svc.set_pc_copy_instead_of_move(true)?;
    let case = &expected()?["add"][1];
    let source = w.download("nested/Old Game (v1.0)")?;
    let mut request = w.request(&source);
    request.title = case["title"].as_str().map(str::to_string);
    let id = w.add(&request)?;
    assert!(source.join("bin/Old.exe").is_file(), "the original stays");
    let copy = w.storage.join("Old Game (v1.0)");
    assert!(copy.join("bin/old.dll").is_file());
    let tag = case["exe_in_tag"].as_str().ok_or("tag")?;
    let tag = tag.replace("{storage}", &w.storage.to_string_lossy());
    let file = case["game_file"].as_str().ok_or("file")?;
    assert_eq!(
        w.game_file(file)?,
        format!("[exe] {tag}\n[pc_client] droiddeck\n")
    );
    assert_eq!(w.refused(&request)?, PcError::AlreadyAdded { game_id: id });
    assert!(copy.join("bin/Old.exe").is_file());
    Ok(())
}

/// Several exes ask for a choice with the candidates; the chosen one is used, even a name that
/// looks like an installer; an exe that is not a Windows image is `not_pe`.
#[test]
fn the_user_chooses_between_several_exes() -> Res {
    let w = world()?;
    let source = w.download("several/Two Exes")?;
    let PcError::AmbiguousExecutable { candidates } = w.refused(&w.request(&source))? else {
        return Err("expected an ambiguity".into());
    };
    let names: Vec<&str> = candidates.iter().map(|c| c.relative.as_str()).collect();
    assert_eq!(names, ["Game.exe", "bin/Game64.exe"]);
    assert!(source.is_dir(), "nothing was moved by a refusal");
    let mut request = w.request(&source);
    request.exe = Some(source.join("bin/Game64.exe").to_string_lossy().into_owned());
    w.add(&request)?;
    let text = w.game_file("Two Exes.localgameid")?;
    assert!(text.starts_with(&format!(
        "[exe] {}",
        w.storage.join("Two Exes/bin/Game64.exe").display()
    )));
    let fake = w.download("not_pe/Fake Game")?;
    let mut request = w.request(&fake);
    request.exe = Some(fake.join("Game.exe").to_string_lossy().into_owned());
    assert_eq!(w.refused(&request)?, PcError::NotPe);
    let outside = PcGameRequest {
        exe: Some("/elsewhere/Game.exe".into()),
        ..w.request(&fake)
    };
    assert_eq!(
        w.svc.add_pc_game(&outside, &NoProgress),
        Err(CoreError::InvalidInput)
    );
    Ok(())
}

/// Folders with nothing to run give their codes and are left alone.
#[test]
fn folders_without_a_game_are_refused_by_code() -> Res {
    let w = world()?;
    for (case, code) in [
        ("installers_only/Setup Only", "no_executable"),
        ("empty/No Exe", "no_executable"),
        ("not_pe/Fake Game", "not_pe"),
    ] {
        let source = w.download(case)?;
        assert_eq!(w.refused(&w.request(&source))?.code(), code, "{case}");
        assert!(source.is_dir());
    }
    assert!(
        !w.games.join("windows").exists(),
        "no game file was written"
    );
    Ok(())
}

/// The client: the default is used when none is given, and a missing, unknown or storage-less
/// client and an unwritable storage are each their own code.
#[test]
fn the_client_and_its_storage_are_checked() -> Res {
    let w = world()?;
    let source = w.download("single/Super_Meat_Boy")?;
    let mut request = w.request(&source);
    request.client = None;
    assert_eq!(w.refused(&request)?, PcError::ClientMissing);
    request.client = Some("retroarch".into());
    assert_eq!(w.refused(&request)?, PcError::ClientUnsupported);
    request.client = Some("nobody".into());
    assert_eq!(w.refused(&request)?, PcError::ClientUnsupported);
    w.svc.set_pc_storage("droiddeck", None)?;
    request.client = Some("droiddeck".into());
    assert_eq!(w.refused(&request)?, PcError::StorageNotSet);
    w.svc.set_pc_storage(
        "droiddeck",
        Some(&w.storage.join("missing").to_string_lossy()),
    )?;
    assert_eq!(w.refused(&request)?, PcError::StorageUnreachable);
    assert!(source.is_dir(), "refusals move nothing");
    w.svc
        .set_pc_storage("droiddeck", Some(&w.storage.to_string_lossy()))?;
    w.svc.set_pc_default_client(Some("droiddeck"))?;
    request.client = None;
    w.add(&request)?;
    assert!(w
        .game_file("Super Meat Boy.localgameid")?
        .contains("[pc_client] droiddeck"));
    Ok(())
}

/// The settings keep what was set, refuse a client without a strategy and list only the
/// installed clients that have one.
#[test]
fn settings_and_installed_clients() -> Res {
    let w = world()?;
    assert_eq!(w.svc.pc_default_client()?, None);
    assert!(!w.svc.pc_copy_instead_of_move()?);
    w.svc.set_pc_default_client(Some("droiddeck"))?;
    w.svc.set_pc_copy_instead_of_move(true)?;
    assert_eq!(w.svc.pc_default_client()?.as_deref(), Some("droiddeck"));
    assert!(w.svc.pc_copy_instead_of_move()?);
    w.svc.set_pc_default_client(None)?;
    assert_eq!(w.svc.pc_default_client()?, None);
    assert_eq!(
        w.svc.set_pc_default_client(Some("retroarch")),
        Err(CoreError::InvalidInput)
    );
    assert_eq!(
        w.svc.set_pc_storage("retroarch", Some("/x")),
        Err(CoreError::InvalidInput)
    );
    assert!(w.svc.pc_clients(&pkgs(&["org.ppsspp.ppsspp"]))?.is_empty());
    let clients = w.svc.pc_clients(&pkgs(&[GAMENATIVE, DROIDDECK]))?;
    let ids: Vec<&str> = clients.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["droiddeck", "gamenative"], "the order of the data");
    assert_eq!(clients[0].strategy.as_str(), "scanned_folder");
    assert_eq!(clients[0].storage_hint, None);
    assert_eq!(clients[1].strategy.as_str(), "scanned_folder_with_id");
    assert_eq!(
        clients[1].storage_hint.as_deref(),
        Some("GameNative/CustomGames")
    );
    assert_eq!(
        clients[0].storage.as_deref(),
        Some(&*w.storage.to_string_lossy())
    );
    Ok(())
}
