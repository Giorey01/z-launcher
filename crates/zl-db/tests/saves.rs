//! The snapshot tables of the saves vault: scopes, pinning, deletion and the blobs in use.

use zl_db::{Db, GameFile, GameKind, NewGame, NewSnapshot, SnapshotFile};

/// Result type of the tests: any error fails the test.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A file record with a fake hash.
fn file(path: &str, size: i64, sha: &str) -> SnapshotFile {
    SnapshotFile {
        path: path.into(),
        size,
        sha256: sha.into(),
        mtime_ms: 7,
    }
}

/// A snapshot of `emulator`/`location` for `game`, taken at `at`.
fn snap(game: Option<i64>, at: i64, reason: &str, files: Vec<SnapshotFile>) -> NewSnapshot {
    NewSnapshot {
        emulator_id: "retroarch".into(),
        location_id: "saves".into(),
        game_id: game,
        platform_id: "snes".into(),
        created_at: at,
        reason: reason.into(),
        label: None,
        digest: format!("d{at}"),
        files,
    }
}

/// A game row to hang snapshots on.
fn add_game(db: &Db) -> Result<i64, Box<dyn std::error::Error>> {
    let root = db.upsert_root("/roms", true)?;
    let new = NewGame {
        root_id: root,
        platform_id: "snes".into(),
        title: "Zelda".into(),
        path: "/roms/snes/zelda.sfc".into(),
        kind: GameKind::Rom,
        size: 1,
        mtime_ms: 1,
        fingerprint: 1,
        files: vec![GameFile {
            path: "/roms/snes/zelda.sfc".into(),
            size: 1,
            mtime_ms: 1,
        }],
        tags: vec![],
    };
    Ok(db.upsert_game(&new, 1)?)
}

#[test]
fn a_snapshot_keeps_its_files_and_its_totals() -> TestResult {
    let mut db = Db::open_in_memory()?;
    let game = add_game(&db)?;
    let id = db.add_snapshot(&snap(
        Some(game),
        10,
        "manual",
        vec![file("a.srm", 5, "aa"), file("b.rtc", 3, "bb")],
    ))?;
    let row = db.snapshot(id)?.ok_or("missing")?;
    assert_eq!((row.size, row.file_count, row.pinned), (8, 2, false));
    assert_eq!(row.game_id, Some(game));
    let files = db.snapshot_files(id)?;
    assert_eq!(
        files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
        vec!["a.srm", "b.rtc"]
    );
    assert_eq!(db.snapshot(id + 100)?, None);
    Ok(())
}

#[test]
fn scopes_are_told_apart_by_game_and_a_shared_one_has_none() -> TestResult {
    let mut db = Db::open_in_memory()?;
    let game = add_game(&db)?;
    let first = db.add_snapshot(&snap(
        Some(game),
        10,
        "session_end",
        vec![file("a", 1, "x")],
    ))?;
    let second = db.add_snapshot(&snap(Some(game), 20, "manual", vec![file("a", 1, "y")]))?;
    let shared = db.add_snapshot(&snap(None, 15, "manual", vec![file("card", 1, "z")]))?;
    let mine: Vec<i64> = db
        .scope_snapshots("retroarch", "saves", Some(game))?
        .iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(mine, vec![second, first], "newest first");
    let none: Vec<i64> = db
        .scope_snapshots("retroarch", "saves", None)?
        .iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(none, vec![shared]);
    assert!(db
        .scope_snapshots("retroarch", "states", Some(game))?
        .is_empty());
    Ok(())
}

#[test]
fn pinning_labels_and_deleting_work_and_the_blobs_in_use_follow() -> TestResult {
    let mut db = Db::open_in_memory()?;
    let a = db.add_snapshot(&snap(
        None,
        1,
        "manual",
        vec![file("f", 1, "keep"), file("g", 1, "shared")],
    ))?;
    let b = db.add_snapshot(&snap(
        None,
        2,
        "manual",
        vec![file("f", 1, "gone"), file("g", 1, "shared")],
    ))?;
    db.set_snapshot_pinned(a, true)?;
    db.set_snapshot_label(a, Some("before the boss"))?;
    let row = db.snapshot(a)?.ok_or("missing")?;
    assert!(row.pinned);
    assert_eq!(row.label.as_deref(), Some("before the boss"));
    db.set_snapshot_label(a, None)?;
    assert_eq!(db.snapshot(a)?.ok_or("missing")?.label, None);
    assert_eq!(db.referenced_blobs()?.len(), 3);
    db.delete_snapshots(&[b])?;
    let blobs = db.referenced_blobs()?;
    assert!(blobs.contains("keep") && blobs.contains("shared") && !blobs.contains("gone"));
    assert!(
        db.snapshot_files(b)?.is_empty(),
        "the files go with the snapshot"
    );
    Ok(())
}

#[test]
fn a_reason_the_spec_does_not_know_is_refused() -> TestResult {
    let mut db = Db::open_in_memory()?;
    assert!(db.add_snapshot(&snap(None, 1, "whenever", vec![])).is_err());
    Ok(())
}

#[test]
fn the_folder_of_an_emulator_is_set_replaced_and_removed() -> TestResult {
    let db = Db::open_in_memory()?;
    assert!(db.save_folders()?.is_empty());
    db.set_save_folder("ppsspp", Some("/sdcard/PSP"))?;
    db.set_save_folder("ppsspp", Some("/sdcard/Other"))?;
    db.set_save_folder("melonds", Some("/sdcard/Game Saves"))?;
    let folders = db.save_folders()?;
    assert_eq!(
        folders.get("ppsspp").map(String::as_str),
        Some("/sdcard/Other")
    );
    assert_eq!(folders.len(), 2);
    db.set_save_folder("ppsspp", None)?;
    assert_eq!(db.save_folders()?.len(), 1);
    Ok(())
}
