//! Backup and restore through the service: a library and its settings carried to another device,
//! the safety copy before a restore, and the refusals.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use zl_core::{
    backup_file_name, BackupGroup, BackupKind, BackupObserver, BackupPlan, CoreError, RestorePlan,
    Service,
};
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// An observer that says nothing and never stops.
fn silent() -> BackupObserver {
    Arc::new(zl_backup::Silent)
}

/// A device: its storage with one game, and a service with the game scanned, a setting and a
/// theme file.
struct Device {
    /// Keeps the folders alive.
    dir: tempfile::TempDir,
    /// The service.
    svc: Service,
}

impl Device {
    /// Builds a device whose game is in `Games/snes/Zelda.sfc` on its own storage.
    fn new() -> Result<Device, Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let roms = dir.path().join("sdcard/Games");
        fs::create_dir_all(roms.join("snes"))?;
        fs::write(roms.join("snes/Zelda.sfc"), b"rom")?;
        let svc = Service::open(&dir.path().join("data"))?;
        svc.add_root(&roms.to_string_lossy(), None)?;
        svc.scan(&NoProgress)?;
        Ok(Device { dir, svc })
    }

    /// The data folder.
    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    /// The storage root.
    fn storage(&self) -> String {
        self.dir
            .path()
            .join("sdcard")
            .to_string_lossy()
            .into_owned()
    }

    /// A plan to back this device up into `dest`.
    fn plan(&self, dest: &Path, groups: Vec<BackupGroup>) -> BackupPlan {
        BackupPlan {
            dest: dest.to_string_lossy().into_owned(),
            kind: BackupKind::Manual,
            groups,
            storage_roots: vec![self.storage()],
            app_version: "0.2.0".into(),
        }
    }

    /// A plan to restore `archive` here, with the safety copy in `safety`.
    fn restore(&self, archive: &Path, safety: &Path) -> RestorePlan {
        RestorePlan {
            archive: archive.to_string_lossy().into_owned(),
            safety_dir: safety.to_string_lossy().into_owned(),
            storage_roots: vec![self.storage()],
            app_version: "0.2.0".into(),
        }
    }
}

#[test]
fn a_backup_restores_the_library_and_the_files_onto_another_device() -> Res {
    let old = Device::new()?;
    old.svc.set_backup_automatic(true)?;
    fs::create_dir_all(old.data().join("jingles"))?;
    fs::write(old.data().join("jingles/start.ogg"), b"jingle")?;
    let zip = old.dir.path().join("backups/b.zip");
    let summary = old.svc.create_backup(&old.plan(&zip, vec![]), &silent())?;
    assert!(summary.entries >= 2 && summary.bytes > 0);
    assert_eq!(
        old.svc.inspect_backup(&zip.to_string_lossy())?.kind,
        BackupKind::Manual
    );

    let new = Device::new()?;
    fs::create_dir_all(new.data().join("themes/leftover"))?;
    let safety = new.dir.path().join("safety");
    let report = new
        .svc
        .restore_backup(&new.restore(&zip, &safety), &silent())?;
    assert!(report.unmapped.is_empty(), "{:?}", report.unmapped);
    assert!(new.svc.backup_automatic()?);
    assert_eq!(fs::read(new.data().join("jingles/start.ogg"))?, b"jingle");
    assert!(!new.data().join("themes/leftover").exists());
    let roots = new.svc.roots()?;
    assert_eq!(roots.len(), 1);
    assert!(
        roots[0].path.starts_with(&new.storage()),
        "{} follows the new storage",
        roots[0].path
    );
    assert_eq!(new.svc.games(None)?.len(), 1);
    Ok(())
}

#[test]
fn a_restore_first_writes_a_safety_backup_of_what_it_replaces() -> Res {
    let old = Device::new()?;
    let zip = old.dir.path().join("b.zip");
    old.svc.create_backup(&old.plan(&zip, vec![]), &silent())?;
    let new = Device::new()?;
    new.svc.set_backup_automatic(true)?;
    let safety = new.dir.path().join("safety");
    new.svc
        .restore_backup(&new.restore(&zip, &safety), &silent())?;
    let kept: Vec<String> = fs::read_dir(&safety)?
        .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].starts_with("ZLauncher-safety-"), "{kept:?}");
    // The safety copy holds the state before the restore: the automatic backup was on.
    let probe = Device::new()?;
    probe.svc.restore_backup(
        &probe.restore(&safety.join(&kept[0]), &probe.dir.path().join("s2")),
        &silent(),
    )?;
    assert!(probe.svc.backup_automatic()?);
    assert!(
        !new.svc.backup_automatic()?,
        "the restore replaced the setting"
    );
    Ok(())
}

#[test]
fn a_damaged_backup_is_refused_before_anything_changes() -> Res {
    let old = Device::new()?;
    let zip = old.dir.path().join("b.zip");
    old.svc.create_backup(&old.plan(&zip, vec![]), &silent())?;
    let mut bytes = fs::read(&zip)?;
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xff;
    fs::write(&zip, bytes)?;
    let new = Device::new()?;
    new.svc.set_backup_automatic(true)?;
    let safety = new.dir.path().join("safety");
    let result = new
        .svc
        .restore_backup(&new.restore(&zip, &safety), &silent());
    assert!(
        matches!(result, Err(CoreError::Backup { .. })),
        "{result:?}"
    );
    assert!(new.svc.backup_automatic()?, "nothing was replaced");
    assert!(
        !safety.exists(),
        "no safety copy for a backup that failed the check"
    );
    Ok(())
}

#[test]
fn the_names_and_the_choices_round_trip() -> Res {
    let device = Device::new()?;
    assert!(!device.svc.backup_automatic()?);
    assert_eq!(device.svc.backup_folder()?, None);
    device.svc.set_backup_folder(Some("content://tree/x"))?;
    assert_eq!(
        device.svc.backup_folder()?.as_deref(),
        Some("content://tree/x")
    );
    device.svc.set_backup_folder(None)?;
    assert_eq!(device.svc.backup_folder()?, None);
    let name = backup_file_name(BackupKind::Automatic);
    assert!(zl_core::list_backups(std::slice::from_ref(&name))
        .iter()
        .any(|b| b.name == name));
    assert!(zl_core::backup_is_due(&[]));
    assert!(!zl_core::backup_is_due(&[name]));
    Ok(())
}
