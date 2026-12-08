//! PC clients that give a game an id (`docs/spec/pc-games.md` §3.4 and §3.5), end to end:
//! GameNative (`scanned_folder_with_id`, the `.gamenative` file) and GameHub Lite (`manual_id`,
//! the id the user copies from the client). The cases are in `fixtures/pc_games/expected.json`.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;
use zl_core::{CoreError, PcAddOutcome, PcError, PcGameRequest, Plan, Service};
use zl_library::NoProgress;
use zl_platforms::{ExtraValue, LaunchIntent, ProfileRef, ResolvedBy};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The folder of the shared fixtures.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pc_games")
}

/// The `client_ids` part of `fixtures/pc_games/expected.json`.
fn cases() -> Result<Value, Box<dyn Error>> {
    let all: Value = serde_json::from_str(&fs::read_to_string(fixtures().join("expected.json"))?)?;
    Ok(all["client_ids"].clone())
}

/// A text of the fixture.
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, Box<dyn Error>> {
    Ok(value[key].as_str().ok_or(key.to_string())?)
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

/// A service with a games folder, a storage folder for GameNative and a downloads folder.
struct World {
    /// Keeps the folders alive.
    _dir: TempDir,
    /// The service under test.
    svc: Service,
    /// The games folder.
    games: PathBuf,
    /// GameNative's `CustomGames`.
    storage: PathBuf,
    /// Where the fixture folders are copied to.
    downloads: PathBuf,
}

/// Builds the world; GameNative's storage folder is set.
fn world() -> Result<World, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let games = dir.path().join("Games");
    let storage = dir.path().join("GameNative").join("CustomGames");
    let downloads = dir.path().join("Download");
    for d in [&games, &storage, &downloads] {
        fs::create_dir_all(d)?;
    }
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&games.to_string_lossy(), None)?;
    svc.set_pc_storage("gamenative", Some(&storage.to_string_lossy()))?;
    Ok(World {
        _dir: dir,
        svc,
        games,
        storage,
        downloads,
    })
}

impl World {
    /// Copies the fixture folder `case` into the downloads and returns its new path.
    fn download(&self, case: &str) -> Result<PathBuf, Box<dyn Error>> {
        let name = Path::new(case).file_name().ok_or("name")?;
        let to = self.downloads.join(name);
        copy_dir(&fixtures().join("folders").join(case), &to)?;
        Ok(to)
    }

    /// A request for `client` and `folder`.
    fn request(client: &str, folder: &Path) -> PcGameRequest {
        PcGameRequest {
            folder: folder.to_string_lossy().into_owned(),
            client: Some(client.into()),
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

    /// The intent of the game's plan on a device that has only `package`, with its profile.
    fn plan(&self, id: i64, package: &str) -> Result<(LaunchIntent, ProfileRef), Box<dyn Error>> {
        match self.svc.plan_launch(id, &[package.to_string()])? {
            Plan::Launch {
                intent,
                profile,
                by,
            } => {
                assert_eq!(by, ResolvedBy::PcClient);
                Ok((*intent, profile))
            }
            Plan::NeedsChoice { .. } => Err("needs a choice".into()),
            Plan::ChooseRunner { .. } => Err("asks for the emulator or the native version".into()),
        }
    }
}

/// The id GameNative would read from the `.gamenative` of `folder`.
fn app_id_of(folder: &Path) -> Result<i64, Box<dyn Error>> {
    let json: Value = serde_json::from_str(&fs::read_to_string(folder.join(".gamenative"))?)?;
    Ok(json["appId"].as_i64().ok_or("appId")?)
}

/// The fixture's lines with `{id}`, `{storage}` and `{folder}` filled in, as the game file.
fn expected_file(lines: &Value, id: &str, storage: &Path, folder: &Path) -> String {
    let mut out = String::new();
    for line in lines
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let line = line
            .replace("{id}", id)
            .replace("{storage}", &storage.to_string_lossy())
            .replace("{folder}", &folder.to_string_lossy());
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The `(key, value)` extras of an intent.
fn extras(intent: &LaunchIntent) -> Vec<(&str, &ExtraValue)> {
    intent
        .extras
        .iter()
        .map(|x| (x.key.as_str(), &x.value))
        .collect()
}

/// GameNative: the folder moves into the storage folder, `.gamenative` gets a positive id that
/// the game file repeats, and the plan launches the custom game by that id with a
/// `container_config` naming the exe even though the folder has only one (the client's own exe
/// filter is narrower than ours).
#[test]
fn gamenative_moves_the_folder_and_writes_the_id() -> Res {
    let w = world()?;
    let case = &cases()?["gamenative"];
    let single = &case["single"];
    let source = w.download(text(single, "folder")?)?;
    let id = w.add(&World::request("gamenative", &source))?;
    let placed = w.storage.join("Super_Meat_Boy");
    assert!(!source.exists(), "moved");
    assert!(placed.join("Game.exe").is_file());
    let app_id = app_id_of(&placed)?;
    assert!(app_id > 0 && app_id <= i64::from(i32::MAX));
    assert_eq!(
        w.game_file(text(single, "game_file")?)?,
        expected_file(&single["lines"], &app_id.to_string(), &w.storage, &source)
    );
    let (intent, profile) = w.plan(id, text(case, "package")?)?;
    assert_eq!(profile.profile, text(case, "profile")?);
    assert_eq!(
        extras(&intent),
        [
            (
                "game_source",
                &ExtraValue::String {
                    value: "CUSTOM_GAME".into()
                }
            ),
            ("app_id", &ExtraValue::Int { value: app_id }),
            (
                "container_config",
                &ExtraValue::String {
                    value: text(single, "container_config")?.into()
                }
            ),
        ]
    );
    Ok(())
}

/// A folder with several exes: the exe chosen is also written as `pc_exe_rel` and the plan adds
/// `container_config` with its relative path; the launch does not read the `exe` line.
#[test]
fn several_exes_add_the_container_config() -> Res {
    let w = world()?;
    let case = &cases()?["gamenative"];
    let several = &case["several_exes"];
    let source = w.download(text(several, "folder")?)?;
    let mut request = World::request("gamenative", &source);
    request.exe = Some(
        source
            .join(text(several, "exe")?)
            .to_string_lossy()
            .into_owned(),
    );
    let id = w.add(&request)?;
    let app_id = app_id_of(&w.storage.join("Two Exes"))?;
    assert_eq!(
        w.game_file(text(several, "game_file")?)?,
        expected_file(&several["lines"], &app_id.to_string(), &w.storage, &source)
    );
    let (intent, _) = w.plan(id, text(case, "package")?)?;
    let keys: Vec<&str> = intent.extras.iter().map(|x| x.key.as_str()).collect();
    assert_eq!(
        keys,
        several["extras"]
            .as_array()
            .map_or(vec![], |a| { a.iter().filter_map(Value::as_str).collect() })
    );
    assert_eq!(
        extras(&intent)[2].1,
        &ExtraValue::String {
            value: text(several, "container_config")?.into()
        }
    );
    // The exe line goes stale when the client moves the folder: the plan must not need it.
    let file = w.games.join("windows").join(text(several, "game_file")?);
    let stale = fs::read_to_string(&file)?
        .replace(&w.storage.to_string_lossy().into_owned(), "/somewhere/else");
    fs::write(&file, stale)?;
    w.svc.scan(&NoProgress)?;
    let (again, _) = w.plan(id, text(case, "package")?)?;
    assert_eq!(again.extras, intent.extras);
    Ok(())
}

/// The id does not collide with the `.gamenative` of another folder of the storage folder: the
/// same game gets the next free number when its first choice is taken.
#[test]
fn the_id_avoids_the_ids_beside_it() -> Res {
    let free = world()?;
    let source = free.download("single/Super_Meat_Boy")?;
    free.add(&World::request("gamenative", &source))?;
    let first = app_id_of(&free.storage.join("Super_Meat_Boy"))?;

    let busy = world()?;
    let neighbour = busy.storage.join("Neighbour");
    fs::create_dir_all(&neighbour)?;
    fs::write(
        neighbour.join(".gamenative"),
        format!("{{\"appId\":{first}}}"),
    )?;
    let source = busy.download("single/Super_Meat_Boy")?;
    busy.add(&World::request("gamenative", &source))?;
    assert_eq!(app_id_of(&busy.storage.join("Super_Meat_Boy"))?, first + 1);
    assert_eq!(app_id_of(&neighbour)?, first, "the neighbour is untouched");
    Ok(())
}

/// The id of a game whose folder the client already moved away is still taken: a new game does
/// not get it, although no folder of the storage folder shows it any more.
#[test]
fn the_id_avoids_the_ids_of_games_the_client_moved() -> Res {
    let w = world()?;
    let source = w.download("single/Super_Meat_Boy")?;
    w.add(&World::request("gamenative", &source))?;
    let first = app_id_of(&w.storage.join("Super_Meat_Boy"))?;
    // GameNative moves the folder away at its first launch, and the exe line goes stale.
    fs::remove_dir_all(w.storage.join("Super_Meat_Boy"))?;
    let file = w.games.join("windows/Super Meat Boy.localgameid");
    let stale = fs::read_to_string(&file)?.replace(
        &w.storage.to_string_lossy().into_owned(),
        "/internal/CustomGames",
    );
    fs::write(&file, stale)?;
    w.svc.scan(&NoProgress)?;
    let again = w.download("single/Super_Meat_Boy")?;
    let mut request = World::request("gamenative", &again);
    request.title = Some("Super Meat Boy Again".into());
    w.add(&request)?;
    assert_eq!(app_id_of(&w.storage.join("Super_Meat_Boy"))?, first + 1);
    Ok(())
}

/// A `.gamenative` already in the folder is reused; a malformed one is replaced by a valid one
/// (the same on every try for that folder name).
#[test]
fn an_existing_id_file_is_reused_and_a_malformed_one_replaced() -> Res {
    let w = world()?;
    let source = w.download("single/Super_Meat_Boy")?;
    fs::write(source.join(".gamenative"), "{\"appId\": 90210}")?;
    w.add(&World::request("gamenative", &source))?;
    let placed = w.storage.join("Super_Meat_Boy");
    assert_eq!(app_id_of(&placed)?, 90210);
    assert!(w
        .game_file("Super Meat Boy.localgameid")?
        .starts_with("[localgameid] 90210\n"));

    let bad = world()?;
    let source = bad.download("single/Super_Meat_Boy")?;
    fs::write(source.join(".gamenative"), "{\"appId\": \"oops\"")?;
    bad.add(&World::request("gamenative", &source))?;
    let fresh = app_id_of(&bad.storage.join("Super_Meat_Boy"))?;
    assert!(fresh > 0);
    let clean = world()?;
    let source = clean.download("single/Super_Meat_Boy")?;
    clean.add(&World::request("gamenative", &source))?;
    assert_eq!(app_id_of(&clean.storage.join("Super_Meat_Boy"))?, fresh);
    Ok(())
}

/// A folder already inside the storage folder is not moved and still gets its id; without a
/// storage folder the add is refused before anything is written.
#[test]
fn the_storage_folder_is_required_and_a_folder_in_it_stays() -> Res {
    let w = world()?;
    let inside = w.storage.join("Super_Meat_Boy");
    copy_dir(&fixtures().join("folders/single/Super_Meat_Boy"), &inside)?;
    w.add(&World::request("gamenative", &inside))?;
    assert!(app_id_of(&inside)? > 0);
    assert!(w
        .game_file("Super Meat Boy.localgameid")?
        .contains(&format!("[exe] {}/Game.exe\n", inside.display())));

    let none = world()?;
    none.svc.set_pc_storage("gamenative", None)?;
    let source = none.download("single/Super_Meat_Boy")?;
    assert_eq!(
        none.refused(&World::request("gamenative", &source))?,
        PcError::StorageNotSet
    );
    assert!(source.is_dir() && !none.games.join("windows").exists());
    Ok(())
}

/// GameHub Lite, first call: no id, so nothing is placed or written and the refusal names the
/// exe to pick in the client; an ambiguous folder is asked about first.
#[test]
fn gamehub_asks_for_the_id_first() -> Res {
    let w = world()?;
    let case = &cases()?["gamehub"];
    let source = w.download(text(case, "folder")?)?;
    let request = World::request(text(case, "client")?, &source);
    assert_eq!(
        w.refused(&request)?,
        PcError::NeedsClientId {
            exe: source.join(text(case, "exe_in_folder")?)
        }
    );
    assert_eq!(
        PcError::NeedsClientId {
            exe: source.clone()
        }
        .code(),
        "needs_client_id"
    );
    assert!(source.join("Game.exe").is_file());
    assert!(!w.games.join("windows").exists(), "nothing was written");
    let several = w.download("several/Two Exes")?;
    assert!(matches!(
        w.refused(&World::request("gamehub-lite", &several))?,
        PcError::AmbiguousExecutable { .. }
    ));
    Ok(())
}

/// GameHub Lite, second call: the id is trimmed, the folder stays where it is, the game file has
/// the fixture's lines and the plan launches by that id; adding again says `already_added`
/// before asking for an id.
#[test]
fn gamehub_adds_with_the_id() -> Res {
    let w = world()?;
    let case = &cases()?["gamehub"];
    let source = w.download(text(case, "folder")?)?;
    let mut request = World::request(text(case, "client")?, &source);
    request.client_id = Some(text(case, "client_id_typed")?.into());
    let id = w.add(&request)?;
    assert!(source.join("Game.exe").is_file(), "nothing moved");
    assert_eq!(
        w.game_file(text(case, "game_file")?)?,
        expected_file(&case["lines"], "", &w.storage, &source)
    );
    let (intent, profile) = w.plan(id, text(case, "package")?)?;
    assert_eq!(profile.profile, text(case, "profile")?);
    assert_eq!(
        extras(&intent),
        [
            ("autoStartGame", &ExtraValue::Bool { value: true }),
            (
                "localGameId",
                &ExtraValue::String {
                    value: "7f3a-91c2".into()
                }
            ),
        ]
    );
    request.client_id = None;
    assert!(matches!(
        w.refused(&request)?,
        PcError::AlreadyAdded { game_id } if game_id == id
    ));
    Ok(())
}

/// A bad id is `bad_client_id` and nothing is placed or written; GameHub has no storage setting.
#[test]
fn gamehub_refuses_bad_ids_and_has_no_storage() -> Res {
    let w = world()?;
    let case = &cases()?["gamehub"];
    let source = w.download(text(case, "folder")?)?;
    let mut request = World::request(text(case, "client")?, &source);
    for bad in case["bad_ids"].as_array().ok_or("bad_ids")? {
        request.client_id = Some(bad.as_str().ok_or("id")?.into());
        assert_eq!(w.refused(&request)?, PcError::BadClientId, "{bad}");
    }
    assert_eq!(PcError::BadClientId.code(), "bad_client_id");
    assert!(!w.games.join("windows").exists());
    assert_eq!(
        w.svc.set_pc_storage("gamehub-lite", Some("/x")),
        Err(CoreError::InvalidInput)
    );
    Ok(())
}

/// The installed clients list says which one needs the user to copy an id and which one has a
/// storage folder hint.
#[test]
fn the_client_list_has_the_hint_and_the_id_flag() -> Res {
    let w = world()?;
    let packages = vec![
        "app.gamenative".to_string(),
        "emuready.gamehub.lite".to_string(),
    ];
    let clients = w.svc.pc_clients(&packages)?;
    let native = clients.iter().find(|c| c.id == "gamenative").ok_or("gn")?;
    let hub = clients
        .iter()
        .find(|c| c.id == "gamehub-lite")
        .ok_or("gh")?;
    assert_eq!(native.strategy.as_str(), "scanned_folder_with_id");
    assert_eq!(
        native.storage_hint.as_deref(),
        Some("GameNative/CustomGames")
    );
    assert!(!native.needs_client_id && native.storage.is_some());
    assert_eq!(hub.package, "emuready.gamehub.lite");
    assert_eq!(native.package, "app.gamenative");
    assert_eq!(hub.strategy.as_str(), "manual_id");
    assert!(hub.needs_client_id && hub.storage_hint.is_none() && hub.storage.is_none());
    Ok(())
}
