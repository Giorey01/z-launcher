//! The Steam games installed in DroidDeck's own library come into the "PC" folder, tied to
//! DroidDeck, from its app manifests on every volume (fixture `fixtures/steam_manifests`).

use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use zl_core::{ClientImportProblem, Plan, Service};
use zl_library::NoProgress;
use zl_platforms::ResolvedBy;
use zl_saves::{AccessError, AccessState, Entry, FileAccess, LocalFs, ShizukuState};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// DroidDeck's Steam library under a volume, as the data names it.
const LIBRARY: &str = "Android/data/com.droiddeck.launcher/files/steam/steamapps";

/// The launcher activities of DroidDeck and GameNative, both able to start Steam games.
const CLIENTS: [&str; 2] = ["com.droiddeck.launcher", "app.gamenative"];

/// The fixture folder of app manifests.
fn manifests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/steam_manifests")
}

/// A service with a games folder and two volumes, the second one holding DroidDeck's library
/// with the fixture's manifests; the volumes' paths are returned.
fn world(dir: &Path) -> Result<(Service, Vec<String>), Box<dyn Error>> {
    let root = dir.join("internal/Games");
    fs::create_dir_all(&root)?;
    let card = dir.join("card");
    fs::create_dir_all(card.join(LIBRARY))?;
    for entry in fs::read_dir(manifests())? {
        let entry = entry?;
        fs::copy(entry.path(), card.join(LIBRARY).join(entry.file_name()))?;
    }
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&root.to_string_lossy(), None)?;
    svc.set_save_access(Arc::new(LocalFs::new(
        &dir.join("internal").to_string_lossy(),
    )));
    let volumes = vec![
        dir.join("internal").to_string_lossy().into_owned(),
        card.to_string_lossy().into_owned(),
    ];
    Ok((svc, volumes))
}

/// The installed games are added once each (the downloading and the broken manifests are not),
/// sit under Steam, and start in DroidDeck even with another Steam client installed. A second
/// import finds them all there; one whose file was deleted is written again.
#[test]
fn installed_games_come_in_tied_to_the_client() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, volumes) = world(dir.path())?;
    let report = svc.import_client_games("droiddeck", &volumes, &NoProgress)?;
    assert_eq!(
        (
            report.installed,
            report.downloading,
            report.added,
            report.present,
            report.problem
        ),
        (3, 1, 3, 0, None)
    );
    let mut titles: Vec<String> = svc
        .games(Some("steam"))?
        .into_iter()
        .map(|g| g.title)
        .collect();
    titles.sort();
    assert_eq!(
        titles,
        ["No Name Folder", "Quiet Lake", "Tiles Deluxe Edition"]
    );
    let game = svc.games(Some("steam"))?.into_iter().next().ok_or("game")?;
    let packages: Vec<String> = CLIENTS.iter().map(|s| s.to_string()).collect();
    let Plan::Launch { profile, by, .. } = svc.plan_launch(game.id, &packages)? else {
        return Err("expected a launch".into());
    };
    assert_eq!(
        (profile.emulator.as_str(), by),
        ("droiddeck", ResolvedBy::PcClient)
    );
    let again = svc.import_client_games("droiddeck", &volumes, &NoProgress)?;
    assert_eq!((again.added, again.present), (0, 3));
    fs::remove_file(
        dir.path()
            .join("internal/Games/steam")
            .join(format!("{}.steamappid", game.title)),
    )?;
    let deleted = svc.import_client_games("droiddeck", &volumes, &NoProgress)?;
    assert_eq!(
        (deleted.added, deleted.present),
        (1, 2),
        "a file deleted before a rescan is written again"
    );
    Ok(())
}

/// File access that cannot reach `Android/data` (Shizuku is off).
struct NoShizuku;

impl FileAccess for NoShizuku {
    /// Shizuku is not running.
    fn state(&self) -> AccessState {
        AccessState {
            storage_root: "/storage/emulated/0".into(),
            all_files: true,
            android_data_direct: false,
            shizuku: ShizukuState::NotRunning,
        }
    }
    /// Nothing can be listed.
    fn list(&self, _dir: &str) -> Result<Vec<Entry>, AccessError> {
        Err(AccessError::Unreachable)
    }
    /// Nothing can be seen.
    fn stat(&self, _path: &str) -> Result<Option<Entry>, AccessError> {
        Err(AccessError::Unreachable)
    }
    /// Nothing can be read.
    fn open(&self, _path: &str) -> Result<Box<dyn Read + Send>, AccessError> {
        Err(AccessError::Unreachable)
    }
    /// Nothing can be written.
    fn write(
        &self,
        _path: &str,
        _source: &mut dyn Read,
        _mtime_ms: i64,
    ) -> Result<u64, AccessError> {
        Err(AccessError::Unreachable)
    }
    /// Nothing can be removed.
    fn remove(&self, _path: &str) -> Result<(), AccessError> {
        Err(AccessError::Unreachable)
    }
}

/// Without Shizuku the library cannot be read; with no library anywhere, or for a client that
/// keeps none, the report says so and nothing is written.
#[test]
fn problems_are_reported_and_nothing_is_written() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, volumes) = world(dir.path())?;
    svc.set_save_access(Arc::new(NoShizuku));
    let blocked = svc.import_client_games("droiddeck", &volumes, &NoProgress)?;
    assert_eq!(blocked.problem, Some(ClientImportProblem::Unreachable));
    svc.set_save_access(Arc::new(LocalFs::new(&volumes[0])));
    let missing = svc.import_client_games("droiddeck", &volumes[..1], &NoProgress)?;
    assert_eq!(missing.problem, Some(ClientImportProblem::NotFound));
    let none = svc.import_client_games("winlator-cmod", &volumes, &NoProgress)?;
    assert_eq!(none.problem, Some(ClientImportProblem::NoLibrary));
    assert!(svc.games(Some("steam"))?.is_empty());
    Ok(())
}
