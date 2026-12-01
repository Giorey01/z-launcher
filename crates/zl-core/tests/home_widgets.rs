//! The widgets of the Home grid (RF-64): the choice kept in order, and the random picks.

use std::fs;

use zl_core::{HomeWidget, Service};
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn std::error::Error>>;

#[test]
fn widgets_are_kept_and_random_picks_come_from_the_library() -> Res {
    let dir = tempfile::tempdir()?;
    let roms = dir.path().join("Games/gba");
    fs::create_dir_all(&roms)?;
    for name in ["A.gba", "B.gba", "C.gba"] {
        fs::write(roms.join(name), name)?;
    }
    let svc = Service::open(&dir.path().join("data"))?;
    assert!(svc.home_widgets()?.is_empty());
    assert_eq!(svc.random_game(1)?, None);
    svc.add_root(&dir.path().join("Games").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    svc.set_home_widgets(&[HomeWidget::Today, HomeWidget::Clock, HomeWidget::Today])?;
    assert_eq!(svc.home_widgets()?, [HomeWidget::Today, HomeWidget::Clock]);
    let ids: Vec<i64> = svc.games(None)?.iter().map(|g| g.id).collect();
    let picked = svc.random_game(42)?.map(|g| g.id);
    assert!(picked.is_some_and(|id| ids.contains(&id)));
    assert_eq!(
        picked,
        svc.random_game(42)?.map(|g| g.id),
        "same seed, same game"
    );
    assert_eq!(svc.random_screenshot(42)?, None);
    Ok(())
}
