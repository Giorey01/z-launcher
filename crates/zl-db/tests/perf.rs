//! Recorded performance sessions: the step-24 migration, the repository, pruning, the cascade and
//! the backup copy that leaves the series out.

use zl_db::{Db, GameFile, GameKind, NewGame, NewPerfRun, NewSession, PerfSave, SessionSource};

/// Result type of the tests: any error fails the test.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A database with one root and two games; the ids of the root and the games.
fn filled() -> Result<(Db, i64, i64, i64), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let root = db.upsert_root("/roms", true)?;
    let mut ids = Vec::new();
    for title in ["A", "B"] {
        let path = format!("/roms/gba/{title}.gba");
        let game = NewGame {
            root_id: root,
            platform_id: "gba".into(),
            title: title.into(),
            path: path.clone(),
            kind: GameKind::Rom,
            size: 1,
            mtime_ms: 1,
            fingerprint: 1,
            files: vec![GameFile {
                path,
                size: 1,
                mtime_ms: 1,
            }],
            tags: vec![],
        };
        ids.push(db.upsert_game(&game, 1)?);
    }
    Ok((db, root, ids[0], ids[1]))
}

/// Starts a recording of `game` at `started_at`.
fn start(db: &Db, game: i64, started_at: i64) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(db.add_perf_run(&NewPerfRun {
        game_id: game,
        started_at,
        interval_ms: 1000,
        shizuku: true,
    })?)
}

/// A close of a recording with `data` as its series.
fn close(data: &[u8]) -> PerfSave<'_> {
    PerfSave {
        ended_at: 2_000,
        complete: true,
        samples: 10,
        frames: 600,
        fps_avg: Some(59.5),
        fps_low1: Some(41.0),
        fps_low01: None,
        frame_time_max_ms: Some(48.2),
        power_avg_mw: Some(6100.0),
        temp_max_c: Some(46.5),
        cpu_load_avg_pct: None,
        gpu_load_avg_pct: Some(61.0),
        hitches: Some(3),
        data,
    }
}

#[test]
fn a_database_at_step_23_gains_the_tables_and_keeps_its_data() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("library.db");
    {
        let conn = rusqlite::Connection::open(&path)?;
        for sql in &zl_db::migrations::MIGRATIONS[..23] {
            conn.execute_batch(sql)?;
        }
        conn.execute_batch("PRAGMA user_version = 23")?;
        conn.execute(
            "INSERT INTO rom_roots (path, enabled, scan_subfolders) VALUES ('/roms', 1, 1)",
            [],
        )?;
        conn.execute("INSERT INTO platforms (id) VALUES ('gba')", [])?;
        conn.execute(
            "INSERT INTO games (root_id, platform_id, title, path, kind, size, mtime, fingerprint, missing, added_at, last_seen_scan)
             VALUES (1, 'gba', 'A', '/roms/gba/a.gba', 'rom', 1, 1, 1, 0, 1, 1)",
            [],
        )?;
        conn.execute(
            "INSERT INTO game_sessions (game_id, started_at, ended_at, seconds, source)
             VALUES (1, 100, 700, 600, 'usage')",
            [],
        )?;
    }
    let db = Db::open(&path)?;
    assert_eq!(db.schema_version()?, 25);
    assert_eq!(zl_db::migrations::MIGRATIONS.len(), 25);
    assert_eq!(db.game_sessions(1)?.len(), 1, "the sessions survive");
    let id = start(&db, 1, 100)?;
    db.save_perf_run(id, &close(b"blob"))?;
    assert_eq!(db.game_perf_runs(1)?.len(), 1);
    db.set_perf_game_always(1, true)?;
    assert!(db.perf_game_always(1)?);
    Ok(())
}

#[test]
fn a_recording_is_started_checkpointed_and_closed() -> TestResult {
    let (db, _, a, _) = filled()?;
    let id = start(&db, a, 1_000)?;
    let row = db.perf_run(id)?.ok_or("no row")?;
    assert!(!row.complete && row.shizuku);
    assert_eq!(
        (row.started_at, row.ended_at, row.samples),
        (1_000, 1_000, 0)
    );
    assert_eq!(db.perf_run_data(id)?, Some(Vec::new()));
    // A checkpoint keeps the recording open.
    let mut checkpoint = close(b"partial");
    checkpoint.complete = false;
    assert!(db.save_perf_run(id, &checkpoint)?);
    assert!(!db.perf_run(id)?.ok_or("no row")?.complete);
    // The close writes the summary and the series.
    assert!(db.save_perf_run(id, &close(b"final series"))?);
    let row = db.perf_run(id)?.ok_or("no row")?;
    assert!(row.complete);
    assert_eq!((row.ended_at, row.samples, row.frames), (2_000, 10, 600));
    assert_eq!(
        (row.fps_avg, row.fps_low1, row.fps_low01),
        (Some(59.5), Some(41.0), None)
    );
    assert_eq!(
        (row.cpu_load_avg_pct, row.gpu_load_avg_pct),
        (None, Some(61.0))
    );
    assert_eq!(db.perf_run_data(id)?.as_deref(), Some(&b"final series"[..]));
    // A recording that does not exist is not saved over.
    assert!(!db.save_perf_run(id + 100, &close(b"x"))?);
    assert!(db.perf_run(id + 100)?.is_none() && db.perf_run_data(id + 100)?.is_none());
    Ok(())
}

#[test]
fn the_runs_of_a_game_are_listed_newest_first() -> TestResult {
    let (db, _, a, b) = filled()?;
    let old = start(&db, a, 100)?;
    let new = start(&db, a, 300)?;
    let mid = start(&db, a, 200)?;
    start(&db, b, 999)?;
    let ids: Vec<i64> = db.game_perf_runs(a)?.iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![new, mid, old]);
    assert!(db.delete_perf_run(mid)?);
    assert!(!db.delete_perf_run(mid)?);
    assert_eq!(db.game_perf_runs(a)?.len(), 2);
    Ok(())
}

#[test]
fn pruning_keeps_the_newest_of_each_game() -> TestResult {
    let (db, _, a, b) = filled()?;
    for i in 0..25 {
        start(&db, a, 1_000 + i)?;
    }
    for i in 0..3 {
        start(&db, b, 5_000 + i)?;
    }
    assert_eq!(db.prune_perf_runs(a, 20)?, 5);
    let kept: Vec<i64> = db.game_perf_runs(a)?.iter().map(|r| r.started_at).collect();
    assert_eq!(kept.len(), 20);
    assert_eq!((kept[0], kept[19]), (1_024, 1_005));
    assert_eq!(db.game_perf_runs(b)?.len(), 3, "another game is not pruned");
    assert_eq!(db.prune_perf_runs(a, 20)?, 0);
    assert_eq!(db.prune_perf_runs(a, 0)?, 20);
    Ok(())
}

#[test]
fn a_removed_game_takes_its_recordings_and_a_removed_session_only_unlinks() -> TestResult {
    let (db, root, a, b) = filled()?;
    let session = db.add_session(&NewSession {
        game_id: a,
        started_at: 100,
        ended_at: 700,
        seconds: 600,
        source: SessionSource::Usage,
    })?;
    let run = start(&db, a, 100)?;
    start(&db, b, 100)?;
    assert!(db.set_perf_run_session(run, Some(session))?);
    assert_eq!(db.perf_run(run)?.ok_or("no row")?.session_id, Some(session));
    assert!(db.delete_session(session)?);
    assert_eq!(db.perf_run(run)?.ok_or("no row")?.session_id, None);
    db.set_perf_game_always(a, true)?;
    db.delete_root(root)?;
    assert!(db.game_perf_runs(a)?.is_empty() && db.game_perf_runs(b)?.is_empty());
    assert!(!db.perf_game_always(a)?);
    Ok(())
}

#[test]
fn recording_every_time_is_a_flag_per_game() -> TestResult {
    let (db, _, a, b) = filled()?;
    assert!(!db.perf_game_always(a)?);
    db.set_perf_game_always(a, true)?;
    db.set_perf_game_always(a, true)?;
    db.set_perf_game_always(b, true)?;
    assert_eq!(db.perf_always_games()?, vec![a, b]);
    db.set_perf_game_always(a, false)?;
    assert!(!db.perf_game_always(a)?);
    assert_eq!(db.perf_always_games()?, vec![b]);
    db.set_perf_game_always(a, false)?;
    Ok(())
}

#[test]
fn the_backup_copy_has_no_series_but_keeps_the_choice_to_record() -> TestResult {
    let dir = tempfile::tempdir()?;
    let live = Db::open(&dir.path().join("live.db"))?;
    let root = live.upsert_root("/roms", true)?;
    let game = NewGame {
        root_id: root,
        platform_id: "gba".into(),
        title: "A".into(),
        path: "/roms/gba/a.gba".into(),
        kind: GameKind::Rom,
        size: 1,
        mtime_ms: 1,
        fingerprint: 1,
        files: vec![],
        tags: vec![],
    };
    let a = live.upsert_game(&game, 1)?;
    let bare = dir.path().join("bare.db");
    live.copy_to(&bare, &[])?;
    let series = vec![7u8; 400_000];
    for i in 0..3 {
        let id = start(&live, a, 100 + i)?;
        live.save_perf_run(id, &close(&series))?;
    }
    live.set_perf_game_always(a, true)?;
    let dest = dir.path().join("copy.db");
    live.copy_to(&dest, &[])?;
    let copy = Db::open(&dest)?;
    assert!(copy.game_perf_runs(a)?.is_empty());
    assert!(copy.perf_game_always(a)?);
    assert_eq!(
        copy.list_roots()?.len(),
        1,
        "the rest of the database is there"
    );
    // The file was shrunk, not left with empty pages where the series were.
    let (with, without) = (
        std::fs::metadata(&dest)?.len(),
        std::fs::metadata(&bare)?.len(),
    );
    assert!(with < without + 8_192, "{with} bytes against {without}");
    // The live database keeps its recordings.
    assert_eq!(live.game_perf_runs(a)?.len(), 3);
    Ok(())
}

#[test]
fn a_database_at_step_24_gains_the_hitch_column_and_old_rows_have_none() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("library.db");
    {
        let conn = rusqlite::Connection::open(&path)?;
        for sql in &zl_db::migrations::MIGRATIONS[..24] {
            conn.execute_batch(sql)?;
        }
        conn.execute_batch("PRAGMA user_version = 24")?;
        conn.execute(
            "INSERT INTO rom_roots (path, enabled, scan_subfolders) VALUES ('/roms', 1, 1)",
            [],
        )?;
        conn.execute("INSERT INTO platforms (id) VALUES ('gba')", [])?;
        conn.execute(
            "INSERT INTO games (root_id, platform_id, title, path, kind, size, mtime, fingerprint, missing, added_at, last_seen_scan)
             VALUES (1, 'gba', 'A', '/roms/gba/a.gba', 'rom', 1, 1, 1, 0, 1, 1)",
            [],
        )?;
        conn.execute(
            "INSERT INTO perf_runs (game_id, started_at, ended_at, interval_ms, frames, fps_avg, data)
             VALUES (1, 100, 700, 1000, 600, 59.0, x'00')",
            [],
        )?;
    }
    let db = Db::open(&path)?;
    assert_eq!(db.schema_version()?, 25);
    let old = db.game_perf_runs(1)?;
    assert_eq!((old.len(), old[0].frames, old[0].hitches), (1, 600, None));
    db.save_perf_run(old[0].id, &close(b"new"))?;
    assert_eq!(db.perf_run(old[0].id)?.ok_or("no row")?.hitches, Some(3));
    Ok(())
}
