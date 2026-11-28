//! The database side of a backup: the consistent copy, the blanked secrets, the path rewrite and
//! the removal of the vault rows.

use std::sync::Arc;

use zl_db::{Db, GameFile, GameKind, NewGame, NewSnapshot, PathMapper};

/// Result type of the tests: any error fails the test.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A database with one root, one game under it and a save folder.
fn filled(dir: &std::path::Path) -> Result<Db, Box<dyn std::error::Error>> {
    let db = Db::open(&dir.join("live.db"))?;
    let root = db.upsert_root("/storage/AAAA-1111/Games", true)?;
    let path = "/storage/AAAA-1111/Games/snes/zelda.sfc";
    let game = NewGame {
        root_id: root,
        platform_id: "snes".into(),
        title: "Zelda".into(),
        path: path.into(),
        kind: GameKind::Rom,
        size: 1,
        mtime_ms: 1,
        fingerprint: 1,
        files: vec![GameFile {
            path: path.into(),
            size: 1,
            mtime_ms: 1,
        }],
        tags: vec![],
    };
    db.upsert_game(&game, 1)?;
    db.set_save_folder("retroarch", Some("/storage/AAAA-1111/saves"))?;
    db.set_setting("media.esde_root", "/storage/AAAA-1111/ES-DE")?;
    db.set_setting("scraper.steamgriddb_key", "secret")?;
    db.set_setting("mode", "smart")?;
    Ok(db)
}

#[test]
fn the_copy_is_complete_versioned_and_without_secrets() -> TestResult {
    let dir = tempfile::tempdir()?;
    let db = filled(dir.path())?;
    let dest = dir.path().join("copy.db");
    db.copy_to(&dest, &["scraper.steamgriddb_key"])?;
    let copy = Db::open(&dest)?;
    assert_eq!(copy.schema_version()?, db.schema_version()?);
    assert_eq!(copy.list_roots()?.len(), 1);
    assert_eq!(
        copy.setting("scraper.steamgriddb_key")?.as_deref(),
        Some("")
    );
    assert_eq!(copy.setting("mode")?.as_deref(), Some("smart"));
    assert_eq!(
        db.setting("scraper.steamgriddb_key")?.as_deref(),
        Some("secret")
    );
    Ok(())
}

#[test]
fn paths_move_with_the_storage_and_unrelated_values_stay() -> TestResult {
    let dir = tempfile::tempdir()?;
    let db = filled(dir.path())?;
    let map: PathMapper = Arc::new(|p| {
        p.strip_prefix("/storage/AAAA-1111")
            .map(|rest| format!("/storage/BBBB-2222{rest}"))
    });
    let changed = db.remap_paths(map, &["media.esde_root"])?;
    // root, game, game file, save folder and the settings row
    assert_eq!(changed, 5);
    let roots = db.list_roots()?;
    assert_eq!(roots[0].path, "/storage/BBBB-2222/Games");
    assert_eq!(
        db.save_folders()?.get("retroarch").map(String::as_str),
        Some("/storage/BBBB-2222/saves")
    );
    assert_eq!(
        db.setting("media.esde_root")?.as_deref(),
        Some("/storage/BBBB-2222/ES-DE")
    );
    assert_eq!(db.setting("mode")?.as_deref(), Some("smart"));
    Ok(())
}

#[test]
fn clearing_the_vault_removes_versions_and_their_files() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mut db = filled(dir.path())?;
    let snapshot = NewSnapshot {
        emulator_id: "retroarch".into(),
        location_id: "saves".into(),
        game_id: None,
        platform_id: "snes".into(),
        created_at: 1,
        reason: "manual".into(),
        label: None,
        digest: "d".into(),
        files: vec![zl_db::SnapshotFile {
            path: "a.srm".into(),
            size: 1,
            sha256: "aa".into(),
            mtime_ms: 1,
        }],
    };
    db.add_snapshot(&snapshot)?;
    assert_eq!(db.clear_save_snapshots()?, 1);
    assert!(db.referenced_blobs()?.is_empty());
    Ok(())
}
