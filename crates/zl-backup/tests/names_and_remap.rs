//! The shared cases of `fixtures/backup/`: file names, retention, the weekly schedule and the
//! rules that move paths between storages. The Kotlin tests read the same names.

use std::path::PathBuf;

use serde_json::Value;
use zl_backup::names::{file_name, is_due, list, parse_name, to_delete};
use zl_backup::{Kind, Manifest, Mapped, Remapper};

/// Result type of the tests: any error fails the test.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A fixture document.
fn fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backup")
        .join(name);
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// The strings of a JSON array.
fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn names_are_written_and_read_back() -> TestResult {
    let doc = fixture("names.json")?;
    for case in doc["names"].as_array().ok_or("names")? {
        let kind = Kind::parse(case["kind"].as_str().ok_or("kind")?).ok_or("known kind")?;
        let created = case["created"].as_i64().ok_or("created")?;
        let name = case["name"].as_str().ok_or("name")?;
        assert_eq!(file_name(kind, created), name);
        let parsed = parse_name(name).ok_or(name)?;
        assert_eq!((parsed.kind, parsed.created), (kind, created), "{name}");
    }
    Ok(())
}

#[test]
fn other_files_are_not_backups() -> TestResult {
    let doc = fixture("names.json")?;
    for name in strings(&doc["not_backups"]) {
        assert!(parse_name(&name).is_none(), "{name}");
    }
    Ok(())
}

#[test]
fn old_automatic_and_safety_copies_are_thinned_and_manual_ones_kept() -> TestResult {
    let doc = fixture("names.json")?;
    let names = strings(&doc["retention"]["names"]);
    let mut wanted = strings(&doc["retention"]["delete"]);
    let mut got = to_delete(&names);
    wanted.sort();
    got.sort();
    assert_eq!(got, wanted);
    assert_eq!(
        list(&names).len(),
        names.len() - 1,
        "notes.txt is not listed"
    );
    assert!(list(&names)
        .windows(2)
        .all(|w| w[0].created >= w[1].created));
    Ok(())
}

#[test]
fn the_weekly_backup_is_due_after_seven_days_of_the_last_automatic_one() -> TestResult {
    let doc = fixture("names.json")?;
    for case in doc["due"].as_array().ok_or("due")? {
        let names = strings(&case["names"]);
        let now = case["now"].as_i64().ok_or("now")?;
        assert_eq!(
            is_due(&names, now),
            case["due"].as_bool().ok_or("due")?,
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn paths_follow_the_storage_or_are_reported() -> TestResult {
    let doc = fixture("remap.json")?;
    for case in doc["cases"].as_array().ok_or("cases")? {
        let mut old = Manifest::new(Kind::Manual, "0", 0);
        old.data_dir = case["old"]["data_dir"].as_str().ok_or("dir")?.to_string();
        old.storage_roots = strings(&case["old"]["storage_roots"]);
        let remapper = Remapper::new(
            &old,
            case["new"]["data_dir"].as_str().ok_or("dir")?,
            &strings(&case["new"]["storage_roots"]),
        );
        for item in case["paths"].as_array().ok_or("paths")? {
            let path = item["path"].as_str().ok_or("path")?;
            let expected = match &item["expect"] {
                Value::String(_) => Mapped::Unchanged,
                other => match (other["to"].as_str(), other["unmapped"].as_str()) {
                    (Some(to), _) => Mapped::To(to.to_string()),
                    (_, Some(root)) => Mapped::Unmapped(root.to_string()),
                    _ => return Err("bad expectation".into()),
                },
            };
            assert_eq!(remapper.map(path), expected, "{} / {path}", case["name"]);
        }
    }
    Ok(())
}
