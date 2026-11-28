//! The `saves` field of `emulators.json` (RF-57): what the shipped data says and the rules that
//! reject a broken update before it reaches a device.

use std::error::Error;

use serde_json::{json, Value};
use zl_platforms::{DbError, PlatformDb, SaveKind};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Embedded platforms text, for building variants.
const PLATFORMS: &str = include_str!("../../../data/platforms.json");
/// Embedded emulators text, for building variants.
const EMULATORS: &str = include_str!("../../../data/emulators.json");

/// The code of the failure of `emulators` with the `saves` of emulator `id` replaced by `saves`.
fn code_with(id: &str, saves: Value) -> Result<Option<&'static str>, Box<dyn Error>> {
    let mut value: Value = serde_json::from_str(EMULATORS)?;
    let list = value["emulators"].as_array_mut().ok_or("no emulators")?;
    let emu = list
        .iter_mut()
        .find(|e| e["id"] == id)
        .ok_or("no emulator")?;
    emu["saves"] = saves;
    Ok(
        match PlatformDb::from_json(PLATFORMS, &serde_json::to_string(&value)?) {
            Err(DbError::Invalid { code, .. }) => Some(code),
            _ => None,
        },
    )
}

/// A one-location data with the given kind, directory and patterns.
fn one(kind: &str, dir: &str, include: &[&str]) -> Value {
    json!({"bases": ["{storage}/X"], "locations": [
        {"id": "a", "kind": kind, "label": "A", "dir": dir, "include": include}]})
}

#[test]
fn the_shipped_data_covers_the_emulators_of_the_thor() -> Res {
    let db = PlatformDb::embedded()?;
    for id in [
        "retroarch",
        "melonds",
        "dolphin",
        "eden",
        "cemu",
        "vita3k",
        "nethersx2",
        "ppsspp",
    ] {
        assert!(db.save_data(id).is_some(), "{id} has no save data");
    }
    let eden = db.save_data("eden").ok_or("no eden")?;
    assert_eq!(eden.bases, vec!["{app_data}/files".to_string()]);
    assert!(eden.locations.iter().any(|l| l.kind == SaveKind::PerGame));
    Ok(())
}

#[test]
fn a_fork_reads_the_data_of_its_parent() -> Res {
    let db = PlatformDb::embedded()?;
    assert_eq!(db.save_data("dolphin-mmjr2"), db.save_data("dolphin"));
    assert!(db.save_data("no-such-emulator").is_none());
    Ok(())
}

#[test]
fn a_per_game_location_must_name_its_game() -> Res {
    assert_eq!(
        code_with("retroarch", one("per_game", "saves", &["*.srm"]))?,
        Some("per_game_without_game_variable")
    );
    assert_eq!(
        code_with("retroarch", one("per_game", "saves", &["{stem}.srm"]))?,
        None
    );
    Ok(())
}

#[test]
fn a_shared_location_must_not_name_a_game() -> Res {
    let code = code_with("retroarch", one("shared", "saves", &["{stem}.srm"]))?;
    assert_eq!(code, Some("shared_with_game_variable"));
    Ok(())
}

#[test]
fn unknown_variables_and_unsafe_paths_are_rejected() -> Res {
    assert_eq!(
        code_with("retroarch", one("shared", "{rom}", &[]))?,
        Some("unknown_save_variable")
    );
    assert_eq!(
        code_with("retroarch", one("shared", "../x", &[]))?,
        Some("unsafe_save_path")
    );
    assert_eq!(
        code_with("retroarch", one("shared", "/abs", &[]))?,
        Some("unsafe_save_path")
    );
    assert_eq!(
        code_with("retroarch", one("shared", "a{", &[]))?,
        Some("bad_save_template")
    );
    let base = json!({"bases": ["{stem}"], "locations": [
        {"id": "a", "kind": "shared", "label": "A", "dir": ""}]});
    assert_eq!(code_with("retroarch", base)?, Some("unknown_save_variable"));
    Ok(())
}

#[test]
fn inheritance_needs_a_parent_with_data_and_nothing_else() -> Res {
    assert_eq!(
        code_with("retroarch", json!({"inherit": "nope"}))?,
        Some("bad_save_inherit")
    );
    assert_eq!(
        code_with("retroarch", json!({"inherit": "retroarch"}))?,
        Some("bad_save_inherit")
    );
    assert_eq!(code_with("retroarch", json!({"inherit": "dolphin"}))?, None);
    assert_eq!(
        code_with(
            "retroarch",
            json!({"inherit": "dolphin", "bases": ["{storage}"]})
        )?,
        Some("bad_save_inherit")
    );
    Ok(())
}

#[test]
fn locations_need_unique_ids_and_known_platforms() -> Res {
    let dup = json!({"locations": [
        {"id": "a", "kind": "shared", "label": "A", "dir": ""},
        {"id": "a", "kind": "shared", "label": "B", "dir": "x"}]});
    assert_eq!(
        code_with("retroarch", dup)?,
        Some("bad_or_duplicate_save_location")
    );
    let plat = json!({"locations": [
        {"id": "a", "kind": "shared", "label": "A", "dir": "", "platforms": ["nowhere"]}]});
    assert_eq!(code_with("retroarch", plat)?, Some("unknown_platform"));
    assert_eq!(
        code_with("retroarch", json!({"locations": []}))?,
        Some("no_save_locations")
    );
    Ok(())
}
