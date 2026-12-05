//! A scan of one Home folder: it reads the console's folders under any of their names and leaves
//! the rest of the library alone.

use std::error::Error;
use std::fs;

use zl_core::Service;
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Scanning SNES reads the folder named after its alias `sfc`, adds its new game, and neither adds
/// the new GBA game nor flags the deleted one: those wait for a full scan.
#[test]
fn folder_scan_reads_aliases_and_leaves_other_consoles() -> Res {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Games");
    fs::create_dir_all(root.join("sfc"))?;
    fs::create_dir_all(root.join("gba"))?;
    fs::write(root.join("sfc/Old.sfc"), b"x")?;
    fs::write(root.join("gba/Kept.gba"), b"x")?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&root.to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    fs::write(root.join("sfc/New.sfc"), b"y")?;
    fs::write(root.join("gba/Later.gba"), b"y")?;
    fs::remove_file(root.join("gba/Kept.gba"))?;
    let summary = svc.scan_folder("snes", &NoProgress)?;
    assert_eq!((summary.added, summary.missing), (1, 0));
    assert_eq!(svc.games(Some("snes"))?.len(), 2);
    let gba: Vec<String> = svc
        .games(Some("gba"))?
        .into_iter()
        .map(|g| g.title)
        .collect();
    assert_eq!(gba, vec!["Kept".to_string()]);
    Ok(())
}
