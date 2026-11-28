//! Making a backup (`docs/spec/backup.md` §4): a consistent copy of the database and the files of
//! the chosen groups in one ZIP, hashed while they are read, with the manifest written last.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};
use zl_config::app::DATABASE_FILE_NAME;
use zl_config::backup as cfg;

use crate::collect::{collect, Source};
use crate::digest::{stream, Counter};
use crate::error::BackupError;
use crate::manifest::{Entry, Group, Kind, Manifest, DB_PREFIX, MANIFEST_NAME};
use crate::observe::{Observe, Phase};

/// What a backup is made from and where it goes.
pub struct CreateRequest<'a> {
    /// Writes a consistent copy of the database at the path and returns its schema version
    /// (see [`snapshot_database`]). The caller's lock on the live database lasts only as long
    /// as this call, not as long as the backup.
    pub snapshot: &'a dyn Fn(&Path) -> Result<u32, BackupError>,
    /// The app data folder.
    pub data_dir: &'a Path,
    /// The ZIP to write; its folder is created, an existing file is replaced.
    pub dest: &'a Path,
    /// Why the backup is made.
    pub kind: Kind,
    /// The optional parts to include.
    pub groups: &'a [Group],
    /// Version of the running app, written in the manifest.
    pub app_version: &'a str,
    /// The storage roots of this device, written in the manifest.
    pub storage_roots: &'a [String],
    /// Unix seconds of the backup.
    pub created: i64,
}

/// The ZIP being written and what has gone into it.
struct Packer<'a> {
    /// The ZIP.
    zip: ZipWriter<File>,
    /// The manifest entries so far.
    entries: Vec<Entry>,
    /// Bytes written and progress.
    counter: Counter<'a>,
}

impl Packer<'_> {
    /// Stores the file at `disk` as `name`, hashing it on the way.
    fn add(&mut self, name: &str, disk: &Path, size: u64) -> Result<(), BackupError> {
        let big = size >= cfg::ZIP64_THRESHOLD_BYTES;
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(cfg::COMPRESSION_LEVEL))
            .large_file(big);
        self.zip.start_file(name, options)?;
        let mut file = File::open(disk)?;
        let zip = &mut self.zip;
        let (size, sha256) = stream(&mut file, &mut self.counter, u64::MAX, &mut |chunk| {
            Ok(zip.write_all(chunk)?)
        })?;
        self.entries.push(Entry {
            path: name.to_string(),
            size,
            sha256,
        });
        Ok(())
    }
}

/// A consistent copy of `db` at `dest` for a backup: one file, same schema, the old settings rows
/// that held keys blanked. Returns the schema version.
pub fn snapshot_database(db: &zl_db::Db, dest: &Path) -> Result<u32, BackupError> {
    db.copy_to(dest, &cfg::SECRET_SETTING_ROWS)?;
    Ok(db.schema_version()?)
}

/// Writes the backup described by `req`. Returns its manifest. The file appears under its final
/// name only when complete; on any failure nothing is left behind.
pub fn create(req: &CreateRequest<'_>, observer: &dyn Observe) -> Result<Manifest, BackupError> {
    let parent = req.dest.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let part = sibling(req.dest, ".part");
    let db_copy = sibling(req.dest, ".db.part");
    let result = write_all(req, observer, &part, &db_copy);
    let _ = fs::remove_file(&db_copy);
    match result {
        Ok(manifest) => {
            fs::rename(&part, req.dest)?;
            Ok(manifest)
        }
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

/// `path` with `suffix` added to its file name.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Does the work of [`create`] into `part`, using `db_copy` for the database copy.
fn write_all(
    req: &CreateRequest<'_>,
    observer: &dyn Observe,
    part: &Path,
    db_copy: &Path,
) -> Result<Manifest, BackupError> {
    let _ = fs::remove_file(db_copy);
    let schema_version = (req.snapshot)(db_copy)?;
    let sources = collect(req.data_dir, req.groups)?;
    let db_size = fs::metadata(db_copy)?.len();
    let total = db_size + sources.iter().map(|s| s.size).sum::<u64>();
    let mut packer = Packer {
        zip: ZipWriter::new(File::create(part)?),
        entries: Vec::new(),
        counter: Counter {
            phase: Phase::Database,
            done: 0,
            total,
            observer,
        },
    };
    packer.add(
        &format!("{DB_PREFIX}{DATABASE_FILE_NAME}"),
        db_copy,
        db_size,
    )?;
    packer.counter.phase = Phase::Files;
    add_sources(&mut packer, &sources)?;
    let mut manifest = Manifest::new(req.kind, req.app_version, req.created);
    manifest.schema_version = schema_version;
    manifest.data_dir = req.data_dir.to_string_lossy().into_owned();
    manifest.storage_roots = req.storage_roots.to_vec();
    manifest.groups = req.groups.to_vec();
    manifest.entries = std::mem::take(&mut packer.entries);
    finish(packer.zip, &manifest)?;
    Ok(manifest)
}

/// Adds every source to the ZIP.
fn add_sources(packer: &mut Packer<'_>, sources: &[Source]) -> Result<(), BackupError> {
    for source in sources {
        packer.add(&source.entry, &source.disk, source.size)?;
    }
    Ok(())
}

/// Writes the manifest as the last entry and closes the ZIP.
fn finish(mut zip: ZipWriter<File>, manifest: &Manifest) -> Result<(), BackupError> {
    let text = serde_json::to_vec_pretty(manifest).map_err(|e| BackupError::Io(e.into()))?;
    zip.start_file(MANIFEST_NAME, SimpleFileOptions::default())?;
    zip.write_all(&text)?;
    let file = zip.finish()?;
    file.sync_all()?;
    Ok(())
}
