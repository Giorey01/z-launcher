//! The `release` field of `emulators.json` (RF-12): what the shipped data says and the rules that
//! reject a broken update before it reaches a device.

use std::error::Error;

use serde_json::{json, Value};
use zl_platforms::{DbError, PlatformDb, SourceKind};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Embedded platforms text, for building variants.
const PLATFORMS: &str = include_str!("../../../data/platforms.json");
/// Embedded emulators text, for building variants.
const EMULATORS: &str = include_str!("../../../data/emulators.json");

/// The code of the failure of the data with the `release` of emulator `id` replaced by `release`.
fn code_with(id: &str, release: Value) -> Result<Option<&'static str>, Box<dyn Error>> {
    let mut value: Value = serde_json::from_str(EMULATORS)?;
    let list = value["emulators"].as_array_mut().ok_or("no emulators")?;
    let emu = list
        .iter_mut()
        .find(|e| e["id"] == id)
        .ok_or("no emulator")?;
    emu["release"] = release;
    Ok(
        match PlatformDb::from_json(PLATFORMS, &serde_json::to_string(&value)?) {
            Err(DbError::Invalid { code, .. }) => Some(code),
            _ => None,
        },
    )
}

#[test]
fn the_shipped_data_names_the_official_sources_of_the_thor_emulators() -> Res {
    let db = PlatformDb::embedded()?;
    let retroarch = db
        .emulator("retroarch")
        .and_then(|e| e.release.as_ref())
        .ok_or("no retroarch source")?;
    assert!(matches!(retroarch.kind, SourceKind::Index { .. }));
    assert_eq!(retroarch.host(), "buildbot.libretro.com");
    let eden = db
        .emulator("eden")
        .and_then(|e| e.release.as_ref())
        .ok_or("no eden source")?;
    assert_eq!(eden.host(), "git.eden-emu.dev");
    let azahar = db
        .emulator("azahar")
        .and_then(|e| e.release.as_ref())
        .ok_or("no azahar source")?;
    assert_eq!(azahar.host(), "api.github.com");
    assert_eq!(azahar.version_pattern(), r"\d+(?:\.\d+)*");
    Ok(())
}

#[test]
fn a_well_formed_source_is_accepted() -> Res {
    let ok = json!({"package": "org.azahar_emu.azahar", "kind": "github",
        "repo": "azahar-emu/azahar", "asset": "x"});
    assert_eq!(code_with("azahar", ok)?, None);
    Ok(())
}

#[test]
fn a_source_with_a_package_the_emulator_does_not_have_is_rejected() -> Res {
    let bad = json!({"package": "not.an.emulator", "kind": "github",
        "repo": "azahar-emu/azahar", "asset": "x"});
    assert_eq!(code_with("azahar", bad)?, Some("bad_release_source"));
    Ok(())
}

#[test]
fn a_repository_that_is_not_owner_and_name_is_rejected() -> Res {
    for repo in ["azahar", "a/b/c", "/b", "a b/c"] {
        let bad = json!({"package": "org.azahar_emu.azahar", "kind": "github",
            "repo": repo, "asset": "x"});
        assert_eq!(
            code_with("azahar", bad)?,
            Some("bad_release_source"),
            "{repo}"
        );
    }
    Ok(())
}

#[test]
fn an_index_must_be_https_and_name_the_version_in_the_download() -> Res {
    let index = |url: &str, download: &str| {
        json!({"package": "com.retroarch.aarch64", "kind": "index", "index_url": url,
            "list_pattern": "(x)", "download_url": download})
    };
    let good = index("https://a.example/", "https://a.example/{version}.apk");
    assert_eq!(code_with("retroarch", good)?, None);
    let plain = index("http://a.example/", "https://a.example/{version}.apk");
    assert_eq!(code_with("retroarch", plain)?, Some("bad_release_source"));
    let fixed = index("https://a.example/", "https://a.example/fixed.apk");
    assert_eq!(code_with("retroarch", fixed)?, Some("bad_release_source"));
    Ok(())
}
