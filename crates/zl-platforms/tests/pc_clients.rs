//! PC clients that run games in containers (`docs/spec/pc-games.md` §3): the Windows path from the
//! drives of the data, the launch plans of `winnative-boot` and `winlator-shortcut`, and the
//! rules the validator applies to `pc_import`.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

use serde_json::Value;
use zl_platforms::{
    DbError, ExtraValue, LaunchContext, LaunchError, LaunchRequest, Outcome, PlatformDb, ResolvedBy,
};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Embedded platforms text, for building variants.
const PLATFORMS: &str = include_str!("../../../data/platforms.json");
/// Embedded emulators text, for building variants.
const EMULATORS: &str = include_str!("../../../data/emulators.json");

/// The shared fixture of the PC games.
fn expected() -> Result<Value, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pc_games/expected.json");
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// The installed list for one package of `emulator`.
fn installed(
    db: &PlatformDb,
    emulator: &str,
) -> Result<Vec<zl_platforms::InstalledEmulator>, Box<dyn Error>> {
    let pkg = &db.emulator(emulator).ok_or("emulator")?.packages[0].package;
    Ok(db.detect_installed(std::slice::from_ref(pkg)).installed)
}

/// A request for a Windows game with these tags.
fn request(tags: &[(&str, &str)]) -> LaunchRequest {
    LaunchRequest {
        context: LaunchContext {
            platform: "windows".into(),
            rom_path: "/games/windows/Game.localgameid".into(),
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
            ..LaunchContext::default()
        },
        ..LaunchRequest::default()
    }
}

/// Every case of the fixture maps as written: the drive with the longest root, nested folders and
/// spaces kept, and nothing when no drive holds the path.
#[test]
fn the_windows_path_follows_the_fixture() -> Res {
    let db = PlatformDb::embedded()?;
    for case in expected()?["winpath"]["cases"].as_array().ok_or("cases")? {
        let client = case["client"].as_str().ok_or("client")?;
        let android = case["android"].as_str().ok_or("android")?;
        let import = db
            .emulator(client)
            .and_then(|e| e.pc_import.as_ref())
            .ok_or("pc_import")?;
        assert_eq!(
            import.windows_path(android).as_deref(),
            case["windows"].as_str(),
            "{client} {android}"
        );
    }
    Ok(())
}

/// WinNative: the game's client beats the platform's order, the exe goes as a Windows path and
/// the container as a number, to the explicit activity.
#[test]
fn winnative_boots_the_exe_in_its_container() -> Res {
    let db = PlatformDb::embedded()?;
    let installed = installed(&db, "winnative")?;
    let req = request(&[
        ("exe", "/storage/emulated/0/Download/My Games/Foo/foo.exe"),
        ("pc_client", "winnative"),
        ("pc_container", "4"),
    ]);
    let Outcome::Launch {
        intent,
        profile,
        by,
    } = db.plan_launch(&installed, &req)?
    else {
        return Err("expected a launch".into());
    };
    assert_eq!(
        (profile.emulator.as_str(), profile.profile.as_str()),
        ("winnative", "winnative-boot")
    );
    assert_eq!(by, ResolvedBy::PcClient);
    assert_eq!(intent.package, "com.winnative.cmod");
    assert_eq!(
        intent.activity.as_deref(),
        Some("com.winlator.cmod.runtime.display.XServerDisplayActivity")
    );
    let extras: Vec<(&str, &ExtraValue)> = intent
        .extras
        .iter()
        .map(|x| (x.key.as_str(), &x.value))
        .collect();
    assert_eq!(
        extras,
        [
            ("container_id", &ExtraValue::Int { value: 4 }),
            (
                "boot_exe",
                &ExtraValue::String {
                    value: "D:\\My Games\\Foo\\foo.exe".into()
                }
            ),
        ]
    );
    Ok(())
}

/// Winlator: the shortcut and the container, nothing else; the Windows path is not in the
/// intent (it is in the shortcut file).
#[test]
fn winlator_starts_the_shortcut_in_its_container() -> Res {
    let db = PlatformDb::embedded()?;
    let installed = installed(&db, "winlator-cmod")?;
    let req = request(&[
        ("exe", "/storage/emulated/0/Download/Foo/foo.exe"),
        ("pc_client", "winlator-cmod"),
        ("pc_container", "2"),
        (
            "pc_shortcut",
            "/storage/emulated/0/Download/Z-Launcher/shortcuts/Foo.desktop",
        ),
    ]);
    let Outcome::Launch {
        intent,
        profile,
        by,
    } = db.plan_launch(&installed, &req)?
    else {
        return Err("expected a launch".into());
    };
    assert_eq!(profile.profile, "winlator-shortcut");
    assert_eq!(by, ResolvedBy::PcClient);
    let extras: Vec<(&str, &ExtraValue)> = intent
        .extras
        .iter()
        .map(|x| (x.key.as_str(), &x.value))
        .collect();
    assert_eq!(
        extras,
        [
            (
                "shortcut_path",
                &ExtraValue::String {
                    value: "/storage/emulated/0/Download/Z-Launcher/shortcuts/Foo.desktop".into()
                }
            ),
            ("container_id", &ExtraValue::Int { value: 2 }),
        ]
    );
    Ok(())
}

/// A tag the profile needs and the game lacks, and an exe outside the drives, are structured
/// errors, never a launch with a hole in it.
#[test]
fn missing_container_and_outside_drives_are_errors() -> Res {
    let db = PlatformDb::embedded()?;
    let installed = installed(&db, "winnative")?;
    let no_container = request(&[
        ("exe", "/storage/emulated/0/Download/a.exe"),
        ("pc_client", "winnative"),
    ]);
    assert_eq!(
        db.plan_launch(&installed, &no_container).err(),
        Some(LaunchError::MissingTag("pc_container".into()))
    );
    let outside = request(&[
        ("exe", "/storage/ABCD-1234/Games/a.exe"),
        ("pc_client", "winnative"),
        ("pc_container", "1"),
    ]);
    assert_eq!(
        db.plan_launch(&installed, &outside).err(),
        Some(LaunchError::OutsideDrives(
            "/storage/ABCD-1234/Games/a.exe".into()
        ))
    );
    Ok(())
}

/// The new profiles are only reached through `pc_client`: for an ordinary Windows game the
/// client keeps its single `winnative` profile, so one installed client still launches without a
/// question.
#[test]
fn the_pc_profiles_are_not_candidates_for_other_games() -> Res {
    let db = PlatformDb::embedded()?;
    for (emulator, profile) in [
        ("winnative", "winnative"),
        ("winlator-cmod", "winlator-cmod"),
    ] {
        let installed = installed(&db, emulator)?;
        let plain = request(&[("localgameid", "123")]);
        let Outcome::Launch {
            profile: chosen,
            by,
            ..
        } = db.plan_launch(&installed, &plain)?
        else {
            return Err("expected a launch".into());
        };
        assert_eq!(
            (chosen.profile.as_str(), by),
            (profile, ResolvedBy::OnlyCandidate)
        );
    }
    Ok(())
}

/// The validation code of the data after `change` edited WinNative's `pc_import`.
fn code_after(change: impl Fn(&mut Value)) -> Result<Option<&'static str>, Box<dyn Error>> {
    code_after_of("winnative", change)
}

/// The validation code of the data after `change` edited the `pc_import` of the emulator `id`.
fn code_after_of(
    id: &str,
    change: impl Fn(&mut Value),
) -> Result<Option<&'static str>, Box<dyn Error>> {
    let mut data: Value = serde_json::from_str(EMULATORS)?;
    let emulators = data["emulators"].as_array_mut().ok_or("emulators")?;
    let winnative = emulators
        .iter_mut()
        .find(|e| e["id"] == id)
        .ok_or("emulator")?;
    change(&mut winnative["pc_import"]);
    Ok(match PlatformDb::from_json(PLATFORMS, &data.to_string()) {
        Err(DbError::Invalid { code, .. }) => Some(code),
        _ => None,
    })
}

/// The data rules of `pc_import`: the drives exist exactly for the strategies that use them, are
/// well formed and unique, and the named profile exists.
#[test]
fn pc_import_is_validated() -> Res {
    assert_eq!(code_after(|_| {})?, None, "the shipped data is valid");
    for (what, root) in [("letter", "d"), ("root", "x/y"), ("root", "/x/")] {
        let code = code_after(|i| i["drives"][0][what] = root.into())?;
        assert_eq!(code, Some("bad_pc_drives"), "{what} {root}");
    }
    let duplicate = code_after(|i| i["drives"][1]["letter"] = "D".into())?;
    assert_eq!(duplicate, Some("bad_pc_drives"));
    let no_profile = code_after(|i| i["profile"] = "nope".into())?;
    assert_eq!(no_profile, Some("unknown_pc_profile"));
    let carries = code_after(|i| i["strategy"] = "scanned_folder".into())?;
    assert_eq!(
        carries,
        Some("bad_pc_drives"),
        "no drives without a strategy that uses them"
    );
    let none = code_after(|i| i["drives"] = Value::Array(Vec::new()))?;
    assert_eq!(none, Some("bad_pc_drives"), "a drive strategy needs drives");
    Ok(())
}

/// The extras of the launch of a GameNative game with these tags.
fn gamenative_extras(
    db: &PlatformDb,
    tags: &[(&str, &str)],
) -> Result<Vec<(String, ExtraValue)>, Box<dyn Error>> {
    let mut all = vec![("pc_client", "gamenative")];
    all.extend_from_slice(tags);
    let Outcome::Launch {
        intent,
        profile,
        by,
    } = db.plan_launch(&installed(db, "gamenative")?, &request(&all))?
    else {
        return Err("expected a launch".into());
    };
    assert_eq!(profile.profile, "gamenative-custom-game");
    assert_eq!(by, ResolvedBy::PcClient);
    Ok(intent
        .extras
        .into_iter()
        .map(|x| (x.key, x.value))
        .collect())
}

/// GameNative: the id from `localgameid` is a number and no exe is read. `container_config` is
/// only there when the game has `pc_exe_rel`, and it is JSON whatever the path holds.
#[test]
fn gamenative_container_config_is_optional_and_json() -> Res {
    let db = PlatformDb::embedded()?;
    let plain = gamenative_extras(&db, &[("localgameid", "4242")])?;
    let keys: Vec<&str> = plain.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["game_source", "app_id"]);
    assert_eq!(plain[1].1, ExtraValue::Int { value: 4242 });
    let path = "bin\\\"x\"/Game \u{e8}.exe";
    let with = gamenative_extras(&db, &[("localgameid", "4242"), ("pc_exe_rel", path)])?;
    let ExtraValue::String { value } = &with[2].1 else {
        return Err("a string".into());
    };
    assert_eq!(with[2].0, "container_config");
    let parsed: Value = serde_json::from_str(value)?;
    assert_eq!(parsed["executablePath"], path);
    assert_eq!(parsed.as_object().map(|o| o.len()), Some(1));
    Ok(())
}

/// An id that is missing or not a number is still an error: only `container_config` is optional.
#[test]
fn gamenative_still_needs_its_id() -> Res {
    let db = PlatformDb::embedded()?;
    let installed = installed(&db, "gamenative")?;
    let none = request(&[("pc_client", "gamenative"), ("pc_exe_rel", "a.exe")]);
    assert_eq!(
        db.plan_launch(&installed, &none).err(),
        Some(LaunchError::MissingTag("localgameid".into()))
    );
    let text = request(&[("pc_client", "gamenative"), ("localgameid", "abc")]);
    assert_eq!(
        db.plan_launch(&installed, &text).err(),
        Some(LaunchError::InvalidInteger("app_id".into()))
    );
    Ok(())
}

/// The two clients of this step carry their strategy and profile in the data, and a profile whose
/// extra is not marked optional still fails the launch when its tag is missing.
#[test]
fn the_id_clients_are_in_the_data() -> Res {
    let db = PlatformDb::embedded()?;
    for (client, strategy, profile) in [
        (
            "gamenative",
            "scanned_folder_with_id",
            "gamenative-custom-game",
        ),
        ("gamehub-lite", "manual_id", "gamehub-lite-local-2"),
    ] {
        let import = db
            .emulator(client)
            .and_then(|e| e.pc_import.as_ref())
            .ok_or("pc_import")?;
        assert_eq!(import.strategy.as_str(), strategy);
        assert_eq!(import.profile.as_deref(), Some(profile));
        assert!(import.drives.is_empty());
        assert!(import.strategy.has_client_id() && !import.strategy.needs_container());
    }
    let mut data: Value = serde_json::from_str(EMULATORS)?;
    let native = data["emulators"]
        .as_array_mut()
        .and_then(|e| e.iter_mut().find(|e| e["id"] == "gamenative"))
        .ok_or("gamenative")?;
    for p in native["profiles"].as_array_mut().ok_or("profiles")? {
        if p["id"] == "gamenative-custom-game" {
            p["intent"]["extras"][2]["optional"] = false.into();
        }
    }
    let strict = PlatformDb::from_json(PLATFORMS, &data.to_string())?;
    let req = request(&[("pc_client", "gamenative"), ("localgameid", "1")]);
    assert_eq!(
        strict
            .plan_launch(&installed(&strict, "gamenative")?, &req)
            .err(),
        Some(LaunchError::MissingTag("pc_exe_rel".into()))
    );
    Ok(())
}

/// The default storage folder of a client: shipped for DroidDeck, and only a relative path of a
/// client that has a storage folder (WinNative, a drive client, has none).
#[test]
fn default_storage_is_a_relative_path_of_a_storage_client() -> Res {
    let data: Value = serde_json::from_str(EMULATORS)?;
    let droiddeck = data["emulators"]
        .as_array()
        .and_then(|a| a.iter().find(|e| e["id"] == "droiddeck"))
        .ok_or("droiddeck")?;
    assert_eq!(
        droiddeck["pc_import"]["default_storage"],
        "Android/data/com.droiddeck.launcher/files/steam"
    );
    for bad in ["/abs/path", "", "a//b", "a/../b", "a/./b", "a/"] {
        let code = code_after_of("droiddeck", |i| i["default_storage"] = bad.into())?;
        assert_eq!(code, Some("bad_pc_default_storage"), "{bad:?}");
    }
    let drive_client = code_after(|i| i["default_storage"] = "Games".into())?;
    assert_eq!(drive_client, Some("bad_pc_default_storage"));
    let fine = code_after_of("droiddeck", |i| i["default_storage"] = "Games/PC".into())?;
    assert_eq!(fine, None);
    Ok(())
}

/// A Steam game imported from DroidDeck's own library names DroidDeck in `pc_client`: with another
/// Steam client installed too, it still starts in DroidDeck, with the Steam profile (the client's
/// import profile only launches exes) and the game's app id.
#[test]
fn a_steam_game_of_a_client_starts_in_that_client() -> Res {
    let db = PlatformDb::embedded()?;
    let packages: Vec<String> = ["droiddeck", "gamenative"]
        .iter()
        .map(|e| {
            Ok(db.emulator(e).ok_or("emulator")?.packages[0]
                .package
                .clone())
        })
        .collect::<Result<_, Box<dyn Error>>>()?;
    let installed = db.detect_installed(&packages).installed;
    let mut req = request(&[("pc_client", "droiddeck"), ("steamappid", "367520")]);
    req.context.platform = "steam".into();
    req.context.rom_path = "/games/steam/Hollow Knight.steamappid".into();
    let Outcome::Launch {
        profile,
        by,
        intent,
        ..
    } = db.plan_launch(&installed, &req)?
    else {
        return Err("expected a launch".into());
    };
    assert_eq!(
        (profile.emulator.as_str(), profile.profile.as_str(), by),
        ("droiddeck", "droiddeck", ResolvedBy::PcClient)
    );
    assert!(intent
        .extras
        .iter()
        .any(|e| e.key == "app_id" && e.value == ExtraValue::Int { value: 367_520 }));
    let mut plain = request(&[("steamappid", "367520")]);
    plain.context.platform = "steam".into();
    assert!(matches!(
        db.plan_launch(&installed, &plain)?,
        Outcome::NeedsChoice { .. }
    ));
    Ok(())
}

/// DroidDeck's Steam library is a relative path in the data; a path that climbs out or an emulator
/// that cannot start Steam games is refused.
#[test]
fn the_steam_library_is_relative_and_needs_a_steam_profile() -> Res {
    let data: Value = serde_json::from_str(EMULATORS)?;
    let droiddeck = data["emulators"]
        .as_array()
        .and_then(|a| a.iter().find(|e| e["id"] == "droiddeck"))
        .ok_or("droiddeck")?;
    assert_eq!(
        droiddeck["pc_import"]["steam_library"],
        "Android/data/com.droiddeck.launcher/files/steam/steamapps"
    );
    for bad in ["../steamapps", "/storage/x/steamapps", "a//b"] {
        let code = code_after_of("droiddeck", |i| i["steam_library"] = bad.into())?;
        assert_eq!(code, Some("bad_pc_steam_library"), "{bad}");
    }
    let no_steam = code_after_of("winlator-cmod", |i| i["steam_library"] = "steamapps".into())?;
    assert_eq!(no_steam, Some("bad_pc_steam_library"));
    Ok(())
}
