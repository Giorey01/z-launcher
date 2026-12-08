//! PC clients that run games in containers (`docs/spec/pc-games.md` §3), end to end: WinNative
//! (`boot_exe`) and Winlator cmod (`desktop_shortcut`). The drives of the data point at
//! `/storage/emulated/0`, so the world swaps in a newer `emulators.json` whose drives point at
//! folders of the test (a newer copy on disk wins, like an update of the data).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tempfile::TempDir;
use zl_core::{CoreError, PcAddOutcome, PcError, PcGameRequest, Plan, Service};
use zl_library::NoProgress;
use zl_platforms::{ExtraValue, LaunchIntent};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The shipped emulators file, to derive the test one from.
const EMULATORS: &str = include_str!("../../../data/emulators.json");
/// Packages of the two clients.
const WINNATIVE: &str = "com.winnative.cmod";
/// Package of Winlator cmod.
const WINLATOR: &str = "com.winlator.cmod";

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

/// A service whose clients see the folders of the test as their drives.
struct World {
    /// Keeps the folders alive.
    _dir: TempDir,
    /// The service under test.
    svc: Service,
    /// The games folder.
    games: PathBuf,
    /// `D:` of both clients.
    download: PathBuf,
    /// `F:` of WinNative.
    phone: PathBuf,
    /// A folder under no drive.
    elsewhere: PathBuf,
}

/// The test copy of the emulators file: the drives of WinNative and Winlator point at the test
/// folders and the version is above the shipped one.
fn emulators_for(download: &Path, phone: &Path) -> Result<String, Box<dyn Error>> {
    let mut data: Value = serde_json::from_str(EMULATORS)?;
    data["version"] = json!(1000);
    for e in data["emulators"].as_array_mut().ok_or("emulators")? {
        let drives = match e["id"].as_str() {
            Some("winnative") => json!([
                {"letter": "D", "root": download.to_string_lossy()},
                {"letter": "F", "root": phone.to_string_lossy()},
            ]),
            Some("winlator-cmod") => json!([{"letter": "D", "root": download.to_string_lossy()}]),
            _ => continue,
        };
        e["pc_import"]["drives"] = drives;
    }
    Ok(serde_json::to_string(&data)?)
}

/// Builds the world.
fn world() -> Result<World, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let games = dir.path().join("Games");
    let download = dir.path().join("Download");
    let phone = dir.path().join("Phone");
    let elsewhere = dir.path().join("Card");
    for d in [&games, &download, &phone, &elsewhere] {
        fs::create_dir_all(d)?;
    }
    let data = dir.path().join("data");
    fs::create_dir_all(&data)?;
    fs::write(
        data.join("emulators.json"),
        emulators_for(&download, &phone)?,
    )?;
    let svc = Service::open(&data)?;
    svc.add_root(&games.to_string_lossy(), None)?;
    Ok(World {
        _dir: dir,
        svc,
        games,
        download,
        phone,
        elsewhere,
    })
}

impl World {
    /// Copies the fixture folder `case` into `place` and returns its new path.
    fn put(&self, case: &str, place: &Path) -> Result<PathBuf, Box<dyn Error>> {
        let name = Path::new(case).file_name().ok_or("name")?;
        let to = place.join(name);
        copy_dir(&fixtures().join("folders").join(case), &to)?;
        Ok(to)
    }

    /// A request for `client` and `folder`.
    fn request(&self, client: &str, folder: &Path) -> PcGameRequest {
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

    /// The intent of the game's plan on a device that has only `package`.
    fn intent(&self, id: i64, package: &str) -> Result<LaunchIntent, Box<dyn Error>> {
        match self.svc.plan_launch(id, &[package.to_string()])? {
            Plan::Launch { intent, .. } => Ok(*intent),
            Plan::NeedsChoice { .. } => Err("needs a choice".into()),
            Plan::ChooseRunner { .. } => Err("asks for the emulator or the native version".into()),
        }
    }
}

/// The extras of an intent as `(key, value)`.
fn extras(intent: &LaunchIntent) -> Vec<(&str, &ExtraValue)> {
    intent
        .extras
        .iter()
        .map(|x| (x.key.as_str(), &x.value))
        .collect()
}

/// WinNative: a folder already under a drive is not touched; the game file has the container, and
/// the plan boots the exe by its Windows path in that container.
#[test]
fn winnative_adds_in_place_and_boots_the_exe() -> Res {
    let w = world()?;
    w.svc.set_pc_container("winnative", Some(7))?;
    let folder = w.put("nested/Old Game (v1.0)", &w.download)?;
    let id = w.add(&w.request("winnative", &folder))?;
    let exe = folder.join("bin/Old.exe");
    assert!(exe.is_file(), "nothing moved");
    assert_eq!(
        w.game_file("Old Game.localgameid")?,
        format!(
            "[exe] {}\n[pc_client] winnative\n[pc_container] 7\n",
            exe.display()
        )
    );
    let intent = w.intent(id, WINNATIVE)?;
    assert_eq!(
        extras(&intent),
        [
            ("container_id", &ExtraValue::Int { value: 7 }),
            (
                "boot_exe",
                &ExtraValue::String {
                    value: "D:\\Old Game (v1.0)\\bin\\Old.exe".into()
                }
            ),
        ]
    );
    Ok(())
}

/// The container of the request beats the default; without either the game is refused with
/// `no_container` and nothing is moved or written.
#[test]
fn a_container_is_needed_and_the_request_wins() -> Res {
    let w = world()?;
    let folder = w.put("single/Super_Meat_Boy", &w.download)?;
    let mut request = w.request("winnative", &folder);
    assert_eq!(w.refused(&request)?, PcError::NoContainer);
    assert_eq!(PcError::NoContainer.code(), "no_container");
    assert!(!w.games.join("windows").exists());
    w.svc.set_pc_container("winnative", Some(2))?;
    request.container = Some(9);
    w.add(&request)?;
    assert!(w
        .game_file("Super Meat Boy.localgameid")?
        .contains("[pc_container] 9\n"));
    request.container = Some(-1);
    assert_eq!(
        w.svc.add_pc_game(&request, &NoProgress),
        Err(CoreError::InvalidInput)
    );
    Ok(())
}

/// The container setting round trips per client, can be cleared, and is refused for a client that
/// has no containers, an unknown one and a negative id.
#[test]
fn the_container_setting_round_trips() -> Res {
    let w = world()?;
    assert_eq!(w.svc.pc_container("winnative")?, None);
    w.svc.set_pc_container("winnative", Some(3))?;
    w.svc.set_pc_container("winlator-cmod", Some(11))?;
    assert_eq!(w.svc.pc_container("winnative")?, Some(3));
    assert_eq!(w.svc.pc_container("winlator-cmod")?, Some(11));
    w.svc.set_pc_container("winnative", None)?;
    assert_eq!(w.svc.pc_container("winnative")?, None);
    assert_eq!(w.svc.pc_container("winlator-cmod")?, Some(11));
    for (client, id) in [
        ("droiddeck", Some(1)),
        ("nobody", Some(1)),
        ("winnative", Some(-4)),
    ] {
        assert_eq!(
            w.svc.set_pc_container(client, id),
            Err(CoreError::InvalidInput),
            "{client} {id:?}"
        );
    }
    Ok(())
}

/// A folder under no drive is `outside_drives` when there is no storage folder, or the storage is
/// itself outside the drives; with a storage under a drive it is moved there. A refusal moves
/// nothing.
#[test]
fn a_folder_outside_the_drives_goes_to_a_storage_under_one() -> Res {
    let w = world()?;
    w.svc.set_pc_container("winnative", Some(1))?;
    let folder = w.put("single/Super_Meat_Boy", &w.elsewhere)?;
    let request = w.request("winnative", &folder);
    assert_eq!(w.refused(&request)?, PcError::OutsideDrives);
    assert_eq!(PcError::OutsideDrives.code(), "outside_drives");
    let outside = w.elsewhere.join("Storage");
    fs::create_dir_all(&outside)?;
    w.svc
        .set_pc_storage("winnative", Some(&outside.to_string_lossy()))?;
    assert_eq!(w.refused(&request)?, PcError::OutsideDrives);
    assert!(folder.is_dir(), "refusals move nothing");
    let inside = w.phone.join("Games");
    fs::create_dir_all(&inside)?;
    w.svc
        .set_pc_storage("winnative", Some(&inside.to_string_lossy()))?;
    let id = w.add(&request)?;
    assert!(!folder.exists(), "moved");
    assert!(inside.join("Super_Meat_Boy/Game.exe").is_file());
    let intent = w.intent(id, WINNATIVE)?;
    assert_eq!(
        extras(&intent)[1],
        (
            "boot_exe",
            &ExtraValue::String {
                value: "F:\\Games\\Super_Meat_Boy\\Game.exe".into()
            }
        )
    );
    Ok(())
}

/// Winlator: the shortcut written is the fixture byte for byte, the game file points at it, the
/// plan carries its path and the container, and adding the same game under another title keeps
/// the first shortcut.
#[test]
fn winlator_gets_a_desktop_shortcut() -> Res {
    let w = world()?;
    let case = &expected()?["shortcut"];
    let folder = w.put(case["folder"].as_str().ok_or("folder")?, &w.download)?;
    let mut request = w.request("winlator-cmod", &folder);
    request.container = case["container"].as_i64();
    request.title = case["title"].as_str().map(str::to_string);
    let id = w.add(&request)?;
    let shortcut = w
        .download
        .join("Z-Launcher/shortcuts")
        .join(case["file"].as_str().ok_or("file")?);
    let want = fs::read_to_string(
        fixtures()
            .join("shortcuts")
            .join(case["file"].as_str().ok_or("file")?),
    )?;
    assert_eq!(fs::read_to_string(&shortcut)?, want);
    let exe = folder.join("bin/Old.exe");
    assert_eq!(
        w.game_file("Old Game.localgameid")?,
        format!(
            "[exe] {}\n[pc_client] winlator-cmod\n[pc_container] 3\n[pc_shortcut] {}\n",
            exe.display(),
            shortcut.display()
        )
    );
    let intent = w.intent(id, WINLATOR)?;
    assert_eq!(
        extras(&intent),
        [
            (
                "shortcut_path",
                &ExtraValue::String {
                    value: shortcut.to_string_lossy().into_owned()
                }
            ),
            ("container_id", &ExtraValue::Int { value: 3 }),
        ]
    );
    assert_eq!(intent.package, WINLATOR);
    assert_eq!(
        intent.activity.as_deref(),
        Some("com.winlator.cmod.XServerDisplayActivity")
    );
    Ok(())
}

/// A game file without a container tag runs in the client's default container, and with neither
/// the plan says the tag is missing.
#[test]
fn the_default_container_fills_a_game_without_one() -> Res {
    let w = world()?;
    let dir = w.games.join("windows");
    fs::create_dir_all(&dir)?;
    let exe = w.download.join("Foo/foo.exe");
    fs::write(
        dir.join("Foo.localgameid"),
        format!("[exe] {}\n[pc_client] winnative\n", exe.display()),
    )?;
    w.svc.scan(&NoProgress)?;
    let id = w.svc.games(Some("windows"))?[0].id;
    assert_eq!(
        w.svc.plan_launch(id, &[WINNATIVE.to_string()]),
        Err(CoreError::Launch {
            code: "missing_tag".into(),
            detail: "pc_container".into()
        })
    );
    w.svc.set_pc_container("winnative", Some(5))?;
    let intent = w.intent(id, WINNATIVE)?;
    assert_eq!(extras(&intent)[0].1, &ExtraValue::Int { value: 5 });
    Ok(())
}

/// The clients list says which ones need a container, their drives and default container, and the
/// Windows path helper follows the drives.
#[test]
fn clients_list_containers_and_drives() -> Res {
    let w = world()?;
    w.svc.set_pc_container("winnative", Some(6))?;
    let packages = [WINNATIVE.to_string(), WINLATOR.to_string()];
    let clients = w.svc.pc_clients(&packages)?;
    let ids: Vec<&str> = clients.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["winlator-cmod", "winnative"]);
    let native = &clients[1];
    assert_eq!(native.strategy.as_str(), "boot_exe");
    assert!(native.needs_container);
    assert_eq!(native.container, Some(6));
    let letters: Vec<&str> = native.drives.iter().map(|d| d.letter.as_str()).collect();
    assert_eq!(letters, ["D", "F"]);
    assert_eq!(clients[0].strategy.as_str(), "desktop_shortcut");
    assert_eq!(clients[0].container, None);
    let under = w.download.join("A B/x.exe");
    assert_eq!(
        w.svc.pc_windows_path("winnative", &under.to_string_lossy()),
        Some("D:\\A B\\x.exe".to_string())
    );
    let card = w.elsewhere.join("x.exe");
    assert_eq!(
        w.svc.pc_windows_path("winnative", &card.to_string_lossy()),
        None
    );
    assert_eq!(w.svc.pc_windows_path("droiddeck", "/a/b"), None);
    Ok(())
}
