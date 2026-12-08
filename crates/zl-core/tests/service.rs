//! End-to-end tests of the service on a real folder tree and a real database file.

use std::error::Error;
use std::fs;
use std::path::Path;

use tempfile::TempDir;
use zl_core::{CoreError, LibraryMode, Plan, Service};
use zl_library::NoProgress;
use zl_platforms::{ProfileRef, ResolvedBy};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// A service over a fresh data folder, with a ROM root laid out like a handheld's `Games` folder.
struct Fixture {
    /// Keeps the folders alive.
    _dir: TempDir,
    /// The ROM root.
    root: String,
    /// The service under test.
    svc: Service,
}

/// Writes an empty file, creating its folders.
fn touch(path: &Path) -> Res {
    fs::create_dir_all(path.parent().ok_or("no parent")?)?;
    fs::write(path, b"x")?;
    Ok(())
}

/// Builds the tree: Ps2, Psp, a Wii U folder game, an aliased folder and a Switch update.
fn fixture(saf_tree: Option<&str>) -> Result<Fixture, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Games");
    touch(&root.join("Ps2/God of War (Europe).iso"))?;
    touch(&root.join("Ps2/systeminfo.txt"))?;
    touch(&root.join("psp/Patapon (Europe).iso"))?;
    touch(&root.join("wiiu/Mario Kart 8 [00050000]/code/MK8.rpx"))?;
    touch(&root.join("wiiu/Mario Kart 8 [00050000]/meta/meta.xml"))?;
    touch(&root.join("sfc/Zelda.sfc"))?;
    touch(&root.join("snes/Mario.sfc"))?;
    touch(&root.join("Switch/Games/Game A.nsp"))?;
    touch(&root.join("Switch/Updates_DLC/Update.nsp"))?;
    let svc = Service::open(&dir.path().join("data"))?;
    let root = root.to_string_lossy().into_owned();
    svc.add_root(&root, saf_tree)?;
    svc.scan(&NoProgress)?;
    Ok(Fixture {
        _dir: dir,
        root,
        svc,
    })
}

/// Package list of a device with the given emulator packages.
fn pkgs(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Platforms are merged by alias, counted without updates, and a Wii U folder is one game.
#[test]
fn scan_lists_platforms_and_games() -> Res {
    let f = fixture(None)?;
    let platforms = f.svc.platforms()?;
    let summary: Vec<(&str, u32)> = platforms.iter().map(|p| (p.id.as_str(), p.games)).collect();
    assert_eq!(
        summary,
        [
            ("snes", 2),
            ("switch", 1),
            ("wiiu", 1),
            ("ps2", 1),
            ("psp", 1)
        ],
        "sorted by display name"
    );
    let wiiu = f.svc.games(Some("wiiu"))?;
    assert_eq!(wiiu.len(), 1);
    assert_eq!(wiiu[0].title, "Mario Kart 8 [00050000]");
    assert_eq!(
        f.svc.games(Some("sfc"))?.len(),
        2,
        "alias asks for the platform"
    );
    assert_eq!(f.svc.games(None)?.len(), 6);
    Ok(())
}

/// A game planned with a root that has a SAF tree gets the document and tree URIs.
#[test]
fn plan_launch_hands_the_saf_document_to_the_emulator() -> Res {
    let tree = "content://com.android.externalstorage.documents/tree/Games";
    let f = fixture(Some(tree))?;
    let game = &f.svc.games(Some("psp"))?[0];
    let Plan::Launch { intent, by, .. } =
        f.svc.plan_launch(game.id, &pkgs(&["org.ppsspp.ppsspp"]))?
    else {
        return Err("expected a launch".into());
    };
    assert_eq!(by, ResolvedBy::OnlyCandidate);
    assert_eq!(intent.package, "org.ppsspp.ppsspp");
    let data = intent.data.ok_or("no data")?;
    assert!(
        data.starts_with(&format!(
            "{tree}/document/Games%2Fpsp%2FPatapon%20(Europe).iso"
        )),
        "{data}"
    );
    assert!(
        intent.uri_grants.iter().any(|g| g.uri == tree),
        "tree grant"
    );
    Ok(())
}

/// Without a SAF tree a profile that needs one reports the missing variable as a code.
#[test]
fn plan_without_a_tree_reports_a_code() -> Res {
    let f = fixture(None)?;
    let game = &f.svc.games(Some("psp"))?[0];
    let err = f
        .svc
        .plan_launch(game.id, &pkgs(&["org.ppsspp.ppsspp"]))
        .err();
    assert!(
        matches!(&err, Some(CoreError::Launch { code, detail }) if code == "missing_variable" && detail == "rom_saf"),
        "{err:?}"
    );
    Ok(())
}

/// Two installed PS2 emulators ask the user; the choice is remembered and a game override wins.
#[test]
fn choice_default_and_override_order() -> Res {
    let tree = "content://com.android.externalstorage.documents/tree/Games";
    let f = fixture(Some(tree))?;
    let both = pkgs(&["xyz.aethersx2.android", "com.armsx2"]);
    let game = f.svc.games(Some("ps2"))?[0].id;
    let Plan::NeedsChoice { candidates } = f.svc.plan_launch(game, &both)? else {
        return Err("expected a choice".into());
    };
    assert_eq!(candidates.len(), 2);
    assert!(candidates.iter().all(|c| !c.emulator_name.is_empty()));
    let first = candidates[0].profile.clone();
    let second = candidates[1].profile.clone();
    f.svc.set_platform_default("ps2", Some(&first))?;
    assert_eq!(f.svc.platform_default("ps2")?, Some(first.clone()));
    let Plan::Launch { profile, by, .. } = f.svc.plan_launch(game, &both)? else {
        return Err("expected a launch".into());
    };
    assert_eq!((profile, by), (first, ResolvedBy::PlatformDefault));
    f.svc.set_game_emulator(game, Some(&second))?;
    let Plan::Launch { profile, by, .. } = f.svc.plan_launch(game, &both)? else {
        return Err("expected a launch".into());
    };
    assert_eq!((profile, by), (second, ResolvedBy::GameOverride));
    f.svc.set_game_emulator(game, None)?;
    assert_eq!(f.svc.game_emulator(game)?, None);
    assert_eq!(
        f.svc.set_game_emulator(9999, None),
        Err(CoreError::NotFound)
    );
    Ok(())
}

/// No installed emulator means an empty choice; a Wii U game launches by its title folder, the
/// one holding `code/` (from the `.rpx` alone Cemu finds no `meta/` and no title id).
#[test]
fn no_emulator_and_wiiu_launch_file() -> Res {
    let tree = "content://com.android.externalstorage.documents/tree/Games";
    let f = fixture(Some(tree))?;
    let ps2 = f.svc.games(Some("ps2"))?[0].id;
    assert_eq!(
        f.svc.plan_launch(ps2, &[])?,
        Plan::NeedsChoice { candidates: vec![] }
    );
    let wiiu = f.svc.games(Some("wiiu"))?[0].id;
    let Plan::Launch { intent, .. } = f.svc.plan_launch(wiiu, &pkgs(&["info.cemu.cemu"]))? else {
        return Err("expected a launch".into());
    };
    let data = intent.data.ok_or("no data")?;
    assert!(
        data.ends_with("Mario%20Kart%208%20%5B00050000%5D"),
        "{data}"
    );
    assert!(intent.uri_grants.iter().any(|g| g.uri == data && g.prefix));
    Ok(())
}

/// Detection proposes defaults only for platforms in the library, and accepting stores them.
#[test]
fn detection_is_limited_to_the_library() -> Res {
    let f = fixture(None)?;
    let packages = pkgs(&[
        "org.ppsspp.ppsspp",
        "org.dolphinemu.dolphinemu",
        "info.cemu.cemu",
    ]);
    let det = f.svc.detect(&packages)?;
    let ids: Vec<&str> = det
        .proposed
        .iter()
        .map(|p| p.platform_id.as_str())
        .collect();
    assert_eq!(ids, ["wiiu", "psp"], "gc and wii are not in the library");
    assert_eq!(det.installed.len(), 3);
    assert_eq!(f.svc.accept_proposed_defaults(&packages)?, 2);
    assert_eq!(f.svc.accept_proposed_defaults(&packages)?, 0, "already set");
    assert_eq!(
        f.svc.platform_default("psp")?,
        Some(ProfileRef::new("ppsspp", "ppsspp", None))
    );
    Ok(())
}

/// Library mode, onboarding and the dock persist across a reopen; the dock holds as many apps as
/// the user's dock size, five unless changed.
#[test]
fn preferences_persist() -> Res {
    let f = fixture(None)?;
    assert_eq!(f.svc.library_mode()?, LibraryMode::Smart);
    assert!(!f.svc.onboarding_done()?);
    f.svc.set_library_mode(LibraryMode::Simple)?;
    f.svc.set_onboarding_done(true)?;
    for p in ["a.one", "b.two", "c.three", "d.four", "e.five"] {
        f.svc.toggle_dock(p)?;
    }
    assert_eq!(f.svc.toggle_dock("f.six"), Err(CoreError::DockFull));
    assert_eq!(
        f.svc.toggle_dock("e.five")?,
        ["a.one", "b.two", "c.three", "d.four"]
    );
    f.svc.update_user_settings(|s| s.dock_apps = 3)?;
    assert_eq!(
        f.svc.toggle_dock("e.five"),
        Err(CoreError::DockFull),
        "a smaller dock is full"
    );
    f.svc.update_user_settings(|s| s.dock_apps = 5)?;
    assert_eq!(f.svc.toggle_dock("b.two")?, ["a.one", "c.three", "d.four"]);
    let data = f._dir.path().join("data");
    let again = Service::open(&data)?;
    assert_eq!(again.library_mode()?, LibraryMode::Simple);
    assert!(again.onboarding_done()?);
    assert_eq!(again.dock()?, ["a.one", "c.three", "d.four"]);
    assert_eq!(again.roots()?.len(), 1);
    assert_eq!(
        again.add_root("relative", None),
        Err(CoreError::InvalidInput)
    );
    let _ = &f.root;
    Ok(())
}

/// Every profile and core of the database survives the stored text form of a reference.
#[test]
fn every_profile_reference_round_trips() -> Res {
    let db = zl_platforms::PlatformDb::embedded()?;
    let mut checked = 0;
    for e in db.emulators() {
        for p in &e.profiles {
            let core = e.cores.values().flatten().next().map(|c| c.id.as_str());
            let r = ProfileRef::new(&e.id, &p.id, core);
            assert_eq!(ProfileRef::from_key(&r.to_key()), Some(r));
            checked += 1;
        }
    }
    assert!(checked > 50);
    Ok(())
}

/// Steam and Windows games share the "PC" folder on the Home, but each keeps its platform: a
/// Steam game still launches through a Steam client with its app id.
#[test]
fn pc_folder_groups_steam_and_windows_games() -> Res {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Games");
    fs::create_dir_all(root.join("steam"))?;
    fs::create_dir_all(root.join("Windows"))?;
    fs::write(
        root.join("steam/Hades.steamappid"),
        "[steamappid] 1145360\n",
    )?;
    fs::write(root.join("Windows/Box.localgameid"), "[localgameid] 42\n")?;
    touch(&root.join("psp/Patapon.iso"))?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&root.to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let summary: Vec<(String, String, u32)> = svc
        .platforms()?
        .into_iter()
        .map(|p| (p.id, p.name, p.games))
        .collect();
    assert_eq!(
        summary,
        [
            ("pcgames".into(), "PC".into(), 2),
            ("psp".into(), "Sony PlayStation Portable".into(), 1)
        ]
    );
    let pc = svc.games(Some("pcgames"))?;
    let platforms: Vec<&str> = pc.iter().map(|g| g.platform_id.as_str()).collect();
    assert_eq!(platforms, ["windows", "steam"], "Box, then Hades");
    assert_eq!(
        svc.games(Some("steam"))?.len(),
        1,
        "a member id asks for itself"
    );
    assert_eq!(svc.folder_platforms("PCGames"), ["windows", "steam"]);
    assert_eq!(
        svc.folder_platforms("PSP"),
        ["psp"],
        "a platform folder is itself"
    );
    let hades = pc[1].id;
    let Plan::Launch {
        intent, profile, ..
    } = svc.plan_launch(hades, &pkgs(&["com.droiddeck.launcher"]))?
    else {
        return Err("expected a launch".into());
    };
    assert_eq!(profile.emulator, "droiddeck");
    assert_eq!(
        intent.action.as_deref(),
        Some("com.droiddeck.launcher.LAUNCH_GAME")
    );
    assert_eq!(intent.extras.len(), 1);
    Ok(())
}

/// A native version filed under the same console as its game: it leaves the grid and goes
/// inside the game; the first launch asks, then the choice holds (the app, or the emulator).
#[test]
fn a_native_version_goes_inside_its_game() -> Res {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Games");
    touch(&root.join("switch/Kirby and the Forgotten Land [01004D300C5AE000][v0].nsp"))?;
    touch(&root.join("switch/Pikmin 4 [0100B7C00933A000][v0].nsp"))?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&root.to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let app = svc.file_app(
        "org.example.native",
        "Kirby and the Forgotten Land",
        "switch",
        &NoProgress,
    )?;
    let games = svc.games(Some("switch"))?;
    assert_eq!(games.len(), 2, "the app is not a tile of its own");
    let kirby = games
        .iter()
        .find(|g| g.title.starts_with("Kirby"))
        .ok_or("kirby")?;
    assert_eq!(kirby.ports.len(), 1);
    assert_eq!(kirby.ports[0].package, "org.example.native");
    assert_eq!(kirby.ports[0].game_id, app);
    assert_eq!(svc.native_ports(kirby.id)?, kirby.ports);
    let installed = pkgs(&["org.example.native"]);
    let Plan::ChooseRunner { ports } = svc.plan_launch(kirby.id, &installed)? else {
        return Err("the first launch asks".into());
    };
    assert_eq!(ports, kirby.ports);
    svc.set_game_runner(kirby.id, Some("org.example.native"))?;
    let Plan::Launch { intent, .. } = svc.plan_launch(kirby.id, &installed)? else {
        return Err("the app starts".into());
    };
    assert_eq!(intent.package, "org.example.native");
    svc.set_game_runner(kirby.id, Some("emulator"))?;
    assert!(
        matches!(
            svc.plan_launch(kirby.id, &installed)?,
            Plan::NeedsChoice { .. }
        ),
        "with the emulator the usual plan runs (no Switch emulator installed here)"
    );
    svc.set_game_runner(kirby.id, Some("org.gone.app"))?;
    assert!(matches!(
        svc.plan_launch(kirby.id, &installed)?,
        Plan::ChooseRunner { .. }
    ));
    let pikmin = games
        .iter()
        .find(|g| g.title.starts_with("Pikmin"))
        .ok_or("pikmin")?;
    assert!(pikmin.ports.is_empty());
    Ok(())
}

/// A recomp filed under a console: written as a `.localgameid` file in the console's existing
/// folder, listed with the console's games, launched as the app itself, taken out again.
#[test]
fn android_apps_filed_under_a_console() -> Res {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Games");
    touch(&root.join("N64/Mario.z64"))?;
    fs::create_dir_all(root.join("psx"))?;
    fs::write(
        root.join("psx/Port.localgameid"),
        "[localgameid] org.example.port\n",
    )?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&root.to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    assert_eq!(
        svc.games(Some("psx"))?.len(),
        1,
        "a hand-written tag file counts"
    );
    let id = svc.file_app(
        "org.example.recomp",
        "Zelda 64: Recompiled",
        "n64",
        &NoProgress,
    )?;
    let written = fs::read_to_string(root.join("N64/Zelda 64 Recompiled.localgameid"))?;
    assert_eq!(written, "[localgameid] org.example.recomp\n");
    let titles: Vec<String> = svc
        .games(Some("n64"))?
        .into_iter()
        .map(|g| g.title)
        .collect();
    assert_eq!(titles, ["Mario", "Zelda 64 Recompiled"]);
    let packages: Vec<Option<String>> = svc
        .games(Some("n64"))?
        .into_iter()
        .map(|g| g.app_package)
        .collect();
    assert_eq!(packages, [None, Some("org.example.recomp".into())]);
    let again = svc.file_app(
        "org.example.recomp",
        "Zelda 64: Recompiled",
        "n64",
        &NoProgress,
    )?;
    assert_eq!(again, id, "filing the same app twice reuses its file");
    let Plan::Launch {
        intent,
        profile,
        by,
    } = svc.plan_launch(id, &pkgs(&["org.example.recomp"]))?
    else {
        return Err("expected a launch".into());
    };
    assert_eq!(by, ResolvedBy::AndroidApp);
    assert_eq!(profile.emulator, "android");
    assert_eq!(intent.package, "org.example.recomp");
    assert_eq!(intent.activity, None);
    svc.unfile_app(id, &NoProgress)?;
    assert!(!root.join("N64/Zelda 64 Recompiled.localgameid").exists());
    assert_eq!(svc.games(Some("n64"))?.len(), 1);
    let rom = svc.games(Some("n64"))?[0].id;
    assert_eq!(
        svc.unfile_app(rom, &NoProgress),
        Err(CoreError::InvalidInput)
    );
    assert_eq!(
        svc.file_app("org.example.recomp", "?", "n64", &NoProgress),
        Err(CoreError::InvalidInput)
    );
    assert_eq!(
        svc.file_app("org.example.recomp", "X", "nope", &NoProgress),
        Err(CoreError::NotFound)
    );
    Ok(())
}

/// The folder of a platform: the one holding its games, then one named after it, else none.
#[test]
fn platform_root_is_where_its_games_are() -> Res {
    let f = fixture(Some("content://tree/games"))?;
    let ps2 = f.svc.platform_root("ps2")?.ok_or("no ps2 folder")?;
    assert_eq!(
        ps2.path,
        format!("{}/Ps2", f.root),
        "the folder of its game, as written on disk"
    );
    assert_eq!(ps2.saf_tree.as_deref(), Some("content://tree/games"));
    let switch = f.svc.platform_root("switch")?.ok_or("no switch folder")?;
    assert_eq!(
        switch.path,
        format!("{}/Switch", f.root),
        "the first folder, not Games/ under it"
    );
    fs::create_dir_all(Path::new(&f.root).join("n64"))?;
    let n64 = f.svc.platform_root("n64")?.ok_or("no n64 folder")?;
    assert_eq!(
        n64.path,
        format!("{}/n64", f.root),
        "no game yet: the folder named after it"
    );
    assert_eq!(f.svc.platform_root("gba")?, None, "no game and no folder");
    assert_eq!(f.svc.platform_root("not-a-platform")?, None);
    Ok(())
}

/// A game whose file vanished is listed as missing, grouped by console order; removing deletes
/// only missing games, and a game that is back is no longer offered.
#[test]
fn missing_games_are_listed_and_removed() -> Res {
    let f = fixture(None)?;
    let live = f.svc.games(None)?.len();
    assert!(f.svc.missing_games()?.is_empty());
    let root = Path::new(&f.root);
    fs::remove_file(root.join("psp/Patapon (Europe).iso"))?;
    fs::remove_file(root.join("Ps2/God of War (Europe).iso"))?;
    f.svc.scan(&NoProgress)?;
    let missing = f.svc.missing_games()?;
    let names: Vec<&str> = missing.iter().map(|g| g.platform_id.as_str()).collect();
    assert_eq!(names, ["ps2", "psp"]);
    assert_eq!(f.svc.games(None)?.len(), live - 2);
    let alive = f.svc.games(None)?[0].id;
    let ids = [missing[0].id, alive];
    assert_eq!(f.svc.remove_missing_games(&ids)?, 1, "live game untouched");
    assert_eq!(f.svc.missing_games()?.len(), 1);
    touch(&root.join("psp/Patapon (Europe).iso"))?;
    f.svc.scan(&NoProgress)?;
    assert!(f.svc.missing_games()?.is_empty());
    assert_eq!(f.svc.games(None)?.len(), live - 1);
    Ok(())
}

/// The year a platform came out, by its id or any alias; engines and stores have none.
#[test]
fn platform_release_year_by_id_or_alias() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = Service::open(&dir.path().join("data"))?;
    assert_eq!(svc.platform_released("wiiu"), Some(2012));
    assert_eq!(svc.platform_released("megadrive"), Some(1988));
    assert_eq!(svc.platform_released("steam"), None);
    assert_eq!(svc.platform_released("not-a-platform"), None);
    Ok(())
}
