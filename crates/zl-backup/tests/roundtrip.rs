//! A backup made from a real data folder and database, checked, damaged on purpose and restored
//! onto another data folder with other storage roots.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};
use zl_backup::{
    check, commit, create, prepare, read_manifest, snapshot_database, verify, BackupError,
    CreateRequest, Group, Kind, Observe, Observer, Progress, Silent, UnmappedKind,
};
use zl_db::{Db, NewSnapshot, SnapshotFile};

/// Result type of the tests: any error fails the test.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Writes `text` to `dir/rel`, creating the folders.
fn put(dir: &Path, rel: &str, text: &str) -> std::io::Result<()> {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap_or(dir))?;
    fs::write(path, text)
}

/// A data folder with a database (a ROM folder on a card, a save folder, a vault version, a key
/// left in an old settings row) and one file in each kind of folder.
fn data_folder(dir: &Path) -> Result<Db, Box<dyn std::error::Error>> {
    put(dir, "themes/night/theme.json", "{}")?;
    put(dir, "assets/sounds/p/a.ogg", "ogg")?;
    put(dir, "user/folders/x.png", "png")?;
    put(dir, "jingles/start.ogg", "jingle")?;
    put(dir, "saves/ab/abcdef", "blob")?;
    put(dir, "media/sgdb/1.png", "cover")?;
    put(dir, "metadata/gametdb/db.xml", "cache")?;
    let mut db = Db::open(&dir.join("library.db"))?;
    db.upsert_root("/storage/1A2B-3C4D/Games", true)?;
    db.upsert_root("/storage/emulated/0/Roms", true)?;
    db.set_save_folder("retroarch", Some("/storage/1A2B-3C4D/saves"))?;
    db.set_setting("scraper.steamgriddb_key", "SECRET")?;
    db.set_setting("mode", "smart")?;
    db.add_snapshot(&NewSnapshot {
        emulator_id: "retroarch".into(),
        location_id: "saves".into(),
        game_id: None,
        platform_id: "snes".into(),
        created_at: 1,
        reason: "manual".into(),
        label: None,
        digest: "d".into(),
        files: vec![SnapshotFile {
            path: "a.srm".into(),
            size: 4,
            sha256: "abcdef".into(),
            mtime_ms: 1,
        }],
    })?;
    Ok(db)
}

/// A backup request over `db` and `data`, written to `dest`.
fn request<'a>(
    snapshot: &'a dyn Fn(&Path) -> Result<u32, BackupError>,
    data: &'a Path,
    dest: &'a Path,
    groups: &'a [Group],
    roots: &'a [String],
) -> CreateRequest<'a> {
    CreateRequest {
        snapshot,
        data_dir: data,
        dest,
        kind: Kind::Manual,
        groups,
        app_version: "0.2.0",
        storage_roots: roots,
        created: 1_767_609_000,
    }
}

/// The storage roots of the device the backup is made on.
fn old_roots() -> Vec<String> {
    vec!["/storage/emulated/0".into(), "/storage/1A2B-3C4D".into()]
}

/// A backup of a fresh data folder with `groups`; returns the folders and the ZIP.
fn made(groups: &[Group]) -> Result<(tempfile::TempDir, PathBuf, Db), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let data = tmp.path().join("data");
    let db = data_folder(&data)?;
    let zip = tmp.path().join("out/backup.zip");
    let snap = |dest: &Path| snapshot_database(&db, dest);
    create(&request(&snap, &data, &zip, groups, &old_roots()), &Silent)?;
    Ok((tmp, zip, db))
}

/// The ZIP at `zip` rewritten with `change` applied to the content of the entry `name`.
fn rewrite(
    zip: &Path,
    name: &str,
    change: impl Fn(Vec<u8>) -> Vec<u8>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = ZipArchive::new(File::open(zip)?)?;
    let mut out = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..input.len() {
        let mut file = input.by_index(i)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let bytes = if file.name() == name {
            change(bytes)
        } else {
            bytes
        };
        out.start_file(file.name(), SimpleFileOptions::default())?;
        out.write_all(&bytes)?;
    }
    fs::write(zip, out.finish()?.into_inner())?;
    Ok(())
}

/// A silent observer, shared.
fn silent() -> Observer {
    Arc::new(Silent)
}

#[test]
fn a_backup_holds_the_essentials_and_the_chosen_groups_but_no_secret_or_cache() -> TestResult {
    let (_tmp, zip, _db) = made(&[Group::Saves])?;
    let manifest = verify(&zip, &Silent)?;
    let paths: Vec<&str> = manifest.entries.iter().map(|e| e.path.as_str()).collect();
    for wanted in [
        "db/library.db",
        "files/themes/night/theme.json",
        "files/assets/sounds/p/a.ogg",
        "files/user/folders/x.png",
        "files/jingles/start.ogg",
        "files/saves/ab/abcdef",
    ] {
        assert!(paths.contains(&wanted), "{wanted} in {paths:?}");
    }
    assert!(!paths
        .iter()
        .any(|p| p.contains("metadata") || p.contains("media")));
    assert_eq!(manifest.secrets, "excluded");
    assert_eq!(manifest.groups, vec![Group::Saves]);
    let extracted = tempfile::tempdir()?;
    zl_archive::ArchiveExtractor::extract(&zip, extracted.path(), None)?;
    let copy = Db::open(&extracted.path().join("db/library.db"))?;
    assert_eq!(
        copy.setting("scraper.steamgriddb_key")?.as_deref(),
        Some("")
    );
    assert_eq!(copy.setting("mode")?.as_deref(), Some("smart"));
    Ok(())
}

#[test]
fn a_changed_file_an_extra_file_and_a_foreign_zip_are_refused() -> TestResult {
    let (_tmp, zip, _db) = made(&[])?;
    rewrite(&zip, "files/jingles/start.ogg", |_| b"other".to_vec())?;
    match verify(&zip, &Silent) {
        Err(BackupError::Damaged { entry }) => assert_eq!(entry, "files/jingles/start.ogg"),
        other => panic!("expected damaged, got {other:?}"),
    }
    let (_tmp2, zip2, _db2) = made(&[])?;
    let mut extra =
        ZipWriter::new_append(fs::OpenOptions::new().read(true).write(true).open(&zip2)?)?;
    extra.start_file("files/user/planted.png", SimpleFileOptions::default())?;
    extra.write_all(b"x")?;
    extra.finish()?;
    assert!(matches!(
        verify(&zip2, &Silent),
        Err(BackupError::Damaged { .. })
    ));
    let text = tempfile::NamedTempFile::new()?;
    fs::write(text.path(), "hello")?;
    assert!(matches!(
        read_manifest(text.path()),
        Err(BackupError::NotABackup)
    ));
    Ok(())
}

#[test]
fn a_newer_format_or_a_newer_database_is_refused_before_anything_changes() -> TestResult {
    let (_tmp, zip, _db) = made(&[])?;
    rewrite(&zip, "manifest.json", |b| {
        String::from_utf8_lossy(&b)
            .replace("\"version\": 1", "\"version\": 2")
            .into_bytes()
    })?;
    assert!(matches!(
        read_manifest(&zip),
        Err(BackupError::NewerFormat { found: 2 })
    ));
    let (_tmp2, zip2, _db2) = made(&[])?;
    rewrite(&zip2, "manifest.json", |b| {
        let text = String::from_utf8_lossy(&b).into_owned();
        let at = text
            .find("\"schema_version\": ")
            .map(|i| i + 18)
            .unwrap_or(0);
        let end = text[at..].find(',').map(|i| at + i).unwrap_or(at);
        format!("{}999{}", &text[..at], &text[end..]).into_bytes()
    })?;
    assert!(matches!(
        check(&zip2, &silent()),
        Err(BackupError::NewerDatabase)
    ));
    Ok(())
}

#[test]
fn restoring_onto_another_device_moves_paths_and_replaces_the_files() -> TestResult {
    let (tmp, zip, _db) = made(&[])?;
    let target = tmp.path().join("new-data");
    put(&target, "themes/old/theme.json", "old")?;
    put(&target, "saves/keep/blob", "kept")?;
    drop(Db::open(&target.join("library.db"))?);
    let roots = vec!["/storage/emulated/0".to_string()];
    let observer = silent();
    let manifest = check(&zip, &observer)?;
    let prepared = prepare(&zip, manifest, &target, &roots, &observer)?;
    let report = commit(prepared, &target)?;
    assert_eq!(report.unmapped.len(), 2, "{:?}", report.unmapped);
    assert!(report
        .unmapped
        .iter()
        .any(|u| u.kind == UnmappedKind::RomFolder && u.path == "/storage/1A2B-3C4D/Games"));
    assert!(report
        .unmapped
        .iter()
        .any(|u| u.kind == UnmappedKind::SaveFolder));
    assert!(report.vault_dropped);
    assert!(target.join("themes/night/theme.json").exists());
    assert!(!target.join("themes/old").exists());
    assert_eq!(fs::read_to_string(target.join("saves/keep/blob"))?, "kept");
    assert!(!target.join("restore-staging").exists());
    let restored = Db::open(&target.join("library.db"))?;
    assert_eq!(restored.setting("mode")?.as_deref(), Some("smart"));
    assert!(restored.referenced_blobs()?.is_empty());
    Ok(())
}

#[test]
fn a_removable_card_that_changed_is_followed_when_it_is_the_only_one() -> TestResult {
    let (tmp, zip, _db) = made(&[Group::Saves])?;
    let target = tmp.path().join("new-data");
    let roots = vec![
        "/storage/emulated/0".to_string(),
        "/storage/9F8E-7D6C".to_string(),
    ];
    let observer = silent();
    let manifest = check(&zip, &observer)?;
    let prepared = prepare(&zip, manifest, &target, &roots, &observer)?;
    let report = commit(prepared, &target)?;
    assert!(report.unmapped.is_empty());
    assert!(!report.vault_dropped);
    let restored = Db::open(&target.join("library.db"))?;
    let paths: Vec<String> = restored.list_roots()?.into_iter().map(|r| r.path).collect();
    assert!(
        paths.contains(&"/storage/9F8E-7D6C/Games".to_string()),
        "{paths:?}"
    );
    assert_eq!(
        restored
            .save_folders()?
            .get("retroarch")
            .map(String::as_str),
        Some("/storage/9F8E-7D6C/saves")
    );
    assert_eq!(fs::read_to_string(target.join("saves/ab/abcdef"))?, "blob");
    Ok(())
}

/// Asks to stop as soon as it is told anything.
struct Stopper(AtomicBool);

impl Observe for Stopper {
    /// Raises the flag.
    fn on_progress(&self, _progress: Progress) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// True once told something.
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[test]
fn stopping_a_backup_leaves_no_file_behind() -> TestResult {
    let tmp = tempfile::tempdir()?;
    let data = tmp.path().join("data");
    let db = data_folder(&data)?;
    let zip = tmp.path().join("out/backup.zip");
    let stopper = Stopper(AtomicBool::new(false));
    let snap = |dest: &Path| snapshot_database(&db, dest);
    let result = create(&request(&snap, &data, &zip, &[], &old_roots()), &stopper);
    assert!(matches!(result, Err(BackupError::Cancelled)));
    let left: Vec<_> = fs::read_dir(tmp.path().join("out"))?.collect();
    assert!(left.is_empty(), "{left:?}");
    Ok(())
}
