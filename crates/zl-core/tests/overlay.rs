//! The overlay choices (switch, on/off, order), the play of the day and the platforms that use
//! both screens (`docs/spec/overlay.md`).

use std::error::Error;
use std::fs;

use zl_config::overlay as cfg;
use zl_core::{CoreError, Service};
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Monday 2024-01-01 00:00 UTC.
const MONDAY: i64 = 1_704_067_200;

/// Turns string literals into the owned keys the service takes.
fn keys(list: &[&str]) -> Vec<String> {
    list.iter().map(|k| (*k).to_string()).collect()
}

/// A service over an empty data folder.
fn service() -> Result<(tempfile::TempDir, Service), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let svc = Service::open(&dir.path().join("data"))?;
    Ok((dir, svc))
}

/// A service over a library of two GBA games, with their ids.
fn library() -> Result<(tempfile::TempDir, Service, Vec<i64>), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Games");
    fs::create_dir_all(root.join("gba"))?;
    for name in ["Alpha", "Beta"] {
        fs::write(root.join(format!("gba/{name}.gba")), b"x")?;
    }
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&root.to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let ids = svc.games(Some("gba"))?.into_iter().map(|g| g.id).collect();
    Ok((dir, svc, ids))
}

#[test]
fn overlays_start_off_and_the_switch_is_kept() -> Res {
    let (dir, svc) = service()?;
    assert_eq!(svc.overlays_enabled()?, cfg::OVERLAYS_ENABLED_DEFAULT);
    svc.set_overlays_enabled(true)?;
    assert!(svc.overlays_enabled()?);
    drop(svc);
    let reopened = Service::open(&dir.path().join("data"))?;
    assert!(
        reopened.overlays_enabled()?,
        "the choice survives a restart"
    );
    reopened.set_overlays_enabled(false)?;
    assert!(!reopened.overlays_enabled()?);
    Ok(())
}

#[test]
fn an_overlay_can_be_turned_off_and_on_and_moved() -> Res {
    let (_dir, svc) = service()?;
    let known = keys(&["p:one", "p:two", "q:three"]);
    svc.set_overlay_on("p:two", false)?;
    svc.move_overlay("q:three", 0, &known)?;
    let choices = svc.overlay_choices(&known)?;
    let listed: Vec<(&str, bool)> = choices.iter().map(|c| (c.key.as_str(), c.on)).collect();
    assert_eq!(
        listed,
        [("q:three", true), ("p:one", true), ("p:two", false)]
    );
    svc.set_overlay_on("p:two", true)?;
    svc.move_overlay("q:three", 99, &known)?;
    let moved: Vec<String> = svc
        .overlay_choices(&known)?
        .into_iter()
        .map(|c| c.key)
        .collect();
    assert_eq!(
        moved,
        ["p:one", "p:two", "q:three"],
        "a position past the end is the last"
    );
    Ok(())
}

#[test]
fn overlays_that_are_not_installed_are_not_listed_and_bad_keys_are_refused() -> Res {
    let (_dir, svc) = service()?;
    svc.move_overlay("p:one", 0, &keys(&["p:one", "p:gone"]))?;
    let listed = svc.overlay_choices(&keys(&["p:one"]))?;
    assert_eq!(listed.len(), 1);
    assert_eq!(
        svc.set_overlay_on("a,b", true),
        Err(CoreError::InvalidInput)
    );
    assert_eq!(
        svc.move_overlay("p:missing", 0, &keys(&["p:one"])),
        Err(CoreError::InvalidInput)
    );
    Ok(())
}

#[test]
fn the_dual_screen_consoles_use_both_screens() -> Res {
    let (_dir, svc) = service()?;
    for platform in ["nds", "n3ds", "wiiu"] {
        assert!(svc.platform_uses_both_screens(platform), "{platform}");
    }
    assert!(!svc.platform_uses_both_screens("snes"));
    assert!(!svc.platform_uses_both_screens("no-such-platform"));
    Ok(())
}

#[test]
fn today_counts_the_sessions_that_started_today_in_the_local_day() -> Res {
    let (_dir, svc, ids) = library()?;
    svc.add_manual_session(ids[0], MONDAY - 3_600, 1_000)?;
    svc.add_manual_session(ids[0], MONDAY + 3_600, 600)?;
    svc.add_manual_session(ids[1], MONDAY + 7_200, 300)?;
    let now = MONDAY + 36_000;
    let utc = svc.today_play(now, 0)?;
    assert_eq!(utc.total_seconds, 900);
    let titles: Vec<&str> = utc.sessions.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Beta", "Alpha"],
        "newest first, with the game's title"
    );
    assert_eq!(utc.sessions[0].seconds, 300);
    // Two hours east of UTC the local day opened at 22:00 UTC on Sunday: the late session counts.
    let east = svc.today_play(now, 2 * 3_600)?;
    assert_eq!(east.total_seconds, 1_900);
    Ok(())
}

#[test]
fn a_day_without_play_is_empty_and_the_list_is_cut() -> Res {
    let (_dir, svc, ids) = library()?;
    let empty = svc.today_play(MONDAY, 0)?;
    assert_eq!((empty.total_seconds, empty.sessions.len()), (0, 0));
    for n in 0..cfg::TODAY_SESSION_LIMIT as i64 + 3 {
        svc.add_manual_session(ids[0], MONDAY + 60 * n, 60)?;
    }
    let day = svc.today_play(MONDAY + 86_000, 0)?;
    assert_eq!(day.sessions.len(), cfg::TODAY_SESSION_LIMIT);
    assert_eq!(
        day.total_seconds,
        60 * (cfg::TODAY_SESSION_LIMIT as i64 + 3),
        "the total counts all"
    );
    Ok(())
}
