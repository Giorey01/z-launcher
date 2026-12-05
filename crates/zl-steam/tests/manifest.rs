//! The app manifests of a `steamapps` folder, from the shared fixture `fixtures/steam_manifests`.

use std::error::Error;
use std::path::{Path, PathBuf};

use serde_json::Value;
use zl_steam::{is_manifest_name, parse_manifest};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The fixture folder.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/steam_manifests")
}

/// What the fixture expects.
fn expected() -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        folder().join("expected.json"),
    )?)?)
}

/// Every manifest reads as the fixture says: id, name (or the install folder), installed bit; a
/// broken one gives nothing.
#[test]
fn manifests_read_as_the_fixture_says() -> Res {
    let data = expected()?;
    for case in data["apps"].as_array().ok_or("apps")? {
        let file = case["file"].as_str().ok_or("file")?;
        assert!(is_manifest_name(file), "{file}");
        let app = parse_manifest(&std::fs::read_to_string(folder().join(file))?);
        match case["app_id"].as_u64() {
            None => assert_eq!(app, None, "{file}"),
            Some(id) => {
                let app = app.ok_or(file)?;
                assert_eq!(u64::from(app.app_id), id, "{file}");
                assert_eq!(app.name, case["name"].as_str().ok_or("name")?, "{file}");
                assert_eq!(
                    app.installed,
                    case["installed"].as_bool().ok_or("installed")?,
                    "{file}"
                );
            }
        }
    }
    Ok(())
}

/// Only `appmanifest_<digits>.acf` is a manifest.
#[test]
fn other_files_are_not_manifests() -> Res {
    for name in expected()?["not_manifests"].as_array().ok_or("list")? {
        let name = name.as_str().ok_or("name")?;
        assert!(!is_manifest_name(name), "{name}");
    }
    Ok(())
}
