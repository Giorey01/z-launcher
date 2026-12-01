//! Screenshots and videos put on the game they were taken in (RF-66): scan, match with the
//! sessions, the user's choice kept, files that are gone forgotten, delete.

use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use zl_core::{CaptureKind, CoreError, Service};
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn std::error::Error>>;

/// Writes `name` in `dir`, dated `secs` (Unix).
fn capture(dir: &Path, name: &str, secs: u64) -> Result<String, Box<dyn std::error::Error>> {
    let path = dir.join(name);
    fs::write(&path, b"x")?;
    File::options()
        .write(true)
        .open(&path)?
        .set_modified(UNIX_EPOCH + Duration::from_secs(secs))?;
    Ok(path.to_string_lossy().into_owned())
}

/// A service over two GBA games and a capture folder.
fn setup(dir: &Path) -> Result<(Service, i64, i64), Box<dyn std::error::Error>> {
    let roms = dir.join("Games/gba");
    fs::create_dir_all(&roms)?;
    fs::write(roms.join("Alpha.gba"), b"a")?;
    fs::write(roms.join("Beta.gba"), b"b")?;
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("Games").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let games = svc.games(Some("gba"))?;
    let id = |t: &str| games.iter().find(|g| g.title.contains(t)).map(|g| g.id);
    Ok((svc, id("Alpha").unwrap_or(0), id("Beta").unwrap_or(0)))
}

#[test]
fn captures_go_to_the_session_and_stay_where_the_user_puts_them() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, beta) = setup(dir.path())?;
    svc.add_manual_session(alpha, 1_000_000, 3_600)?;
    svc.add_manual_session(beta, 2_000_000, 600)?;
    let shots = dir.path().join("Shots");
    fs::create_dir_all(shots.join("sub"))?;
    let a = capture(&shots, "a.png", 1_001_000)?;
    let b = capture(&shots.join("sub"), "b.mp4", 2_000_650)?;
    let none = capture(&shots, "c.jpg", 5_000_000)?;
    capture(&shots, "notes.txt", 1_001_000)?;
    let folders = vec![shots.to_string_lossy().into_owned()];
    let scan = svc.scan_captures(&folders)?;
    assert_eq!((scan.found, scan.on_a_game, scan.removed), (3, 2, 0));
    let of_alpha = svc.captures(Some(alpha))?;
    assert_eq!(of_alpha.len(), 1);
    assert_eq!(of_alpha[0].path, a);
    let of_beta = svc.captures(Some(beta))?;
    assert_eq!(
        (of_beta[0].path.as_str(), of_beta[0].kind),
        (b.as_str(), CaptureKind::Video)
    );

    svc.move_capture(&none, Some(beta))?;
    svc.set_capture_favorite(&none, true)?;
    svc.scan_captures(&folders)?;
    let moved = svc.captures(Some(beta))?;
    assert!(moved
        .iter()
        .any(|c| c.path == none && c.manual && c.favorite));

    fs::remove_file(&b)?;
    let again = svc.scan_captures(&folders)?;
    assert_eq!(again.removed, 1);
    svc.delete_capture(&a)?;
    assert!(!Path::new(&a).exists());
    assert_eq!(svc.captures(None)?.len(), 1);
    assert_eq!(svc.delete_capture(&a), Err(CoreError::NotFound));
    assert_eq!(
        svc.move_capture(&none, Some(9_999)),
        Err(CoreError::NotFound)
    );
    Ok(())
}
