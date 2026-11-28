//! The repository of the achievements: hash and match per game, cached readings, game lists.

use zl_db::{AchievementGame, CachedAchievements, Db, GameFile, GameKind, NewGame};

/// Result type of the tests: any error fails the test.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A database with one game; its id.
fn with_game() -> Result<(Db, i64), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let root = db.upsert_root("/roms", true)?;
    let id = db.upsert_game(
        &NewGame {
            root_id: root,
            platform_id: "snes".into(),
            title: "A".into(),
            path: "/roms/snes/a.sfc".into(),
            kind: GameKind::Rom,
            size: 10,
            mtime_ms: 5,
            fingerprint: 1,
            files: vec![GameFile {
                path: "/roms/snes/a.sfc".into(),
                size: 10,
                mtime_ms: 5,
            }],
            tags: vec![],
        },
        1,
    )?;
    Ok((db, id))
}

/// A row for `game_id`.
fn row(game_id: i64) -> AchievementGame {
    AchievementGame {
        game_id,
        console_id: 3,
        ra_hash: Some("ab".repeat(16)),
        hash_error: None,
        file_path: Some("/roms/snes/a.sfc".into()),
        file_size: Some(10),
        file_mtime: Some(5),
        ra_game_id: Some(1234),
        match_source: Some("hash".into()),
        checked_at: 100,
    }
}

#[test]
fn the_hash_and_the_match_of_a_game_are_stored_and_replaced() -> TestResult {
    let (db, id) = with_game()?;
    assert_eq!(db.achievement_game(id)?, None);
    db.save_achievement_game(&row(id))?;
    assert_eq!(db.achievement_game(id)?, Some(row(id)));
    let manual = AchievementGame {
        match_source: Some("manual".into()),
        ra_game_id: Some(9),
        ..row(id)
    };
    db.save_achievement_game(&manual)?;
    assert_eq!(db.achievement_game(id)?, Some(manual));
    db.forget_achievements(id)?;
    assert_eq!(db.achievement_game(id)?, None);
    Ok(())
}

#[test]
fn readings_are_kept_per_service_and_the_latest_gives_the_counts() -> TestResult {
    let (db, id) = with_game()?;
    assert_eq!(db.achievement_counts(id)?, None);
    let reading = |at, unlocked| CachedAchievements {
        fetched_at: at,
        total: 40,
        unlocked,
        body: "{}".into(),
    };
    db.save_cached_achievements(id, "ra", &reading(100, 12))?;
    db.save_cached_achievements(id, "steam", &reading(50, 3))?;
    assert_eq!(db.achievement_counts(id)?, Some((12, 40)));
    db.save_cached_achievements(id, "ra", &reading(200, 13))?;
    assert_eq!(db.cached_achievements(id, "ra")?, Some(reading(200, 13)));
    assert_eq!(db.cached_achievements(id, "steam")?, Some(reading(50, 3)));
    db.forget_achievements(id)?;
    assert_eq!(db.cached_achievements(id, "ra")?, None);
    Ok(())
}

#[test]
fn game_lists_are_kept_per_console() -> TestResult {
    let (db, _) = with_game()?;
    assert_eq!(db.ra_game_list(3)?, None);
    db.save_ra_game_list(3, 10, "[1]")?;
    db.save_ra_game_list(3, 20, "[2]")?;
    db.save_ra_game_list(4, 30, "[3]")?;
    assert_eq!(db.ra_game_list(3)?, Some((20, "[2]".to_string())));
    assert_eq!(db.ra_game_list(4)?, Some((30, "[3]".to_string())));
    Ok(())
}
