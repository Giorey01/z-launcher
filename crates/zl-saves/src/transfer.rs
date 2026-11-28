//! Export and import (`docs/spec/saves.md` §8): a ZIP with a manifest and the files, or the raw
//! files. An import only fills the store; it never writes into an emulator's folder.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};
use zl_config::saves as cfg;

use crate::access::FileAccess;
use crate::blobs::{is_sha256, BlobStore};
use crate::error::SaveError;
use crate::snapshot::FileRecord;

/// Name of the manifest inside the ZIP. A format fact.
pub const MANIFEST_NAME: &str = "zlsaves.json";
/// Folder of the files inside the ZIP. A format fact.
const FILES_PREFIX: &str = "files/";
/// The `format` of the manifest. A format fact.
const FORMAT: &str = "zl-saves";
/// The `version` of the manifest this code writes and reads. A format fact.
const VERSION: u32 = 1;
/// Longest path an imported file may have.
const MAX_PATH_BYTES: usize = 1024;

/// A file listed in the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    /// Relative path with `/`.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// Lower-case hex SHA-256.
    pub sha256: String,
}

/// The manifest of an exported ZIP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always `zl-saves`.
    pub format: String,
    /// Version of the manifest.
    pub version: u32,
    /// Emulator id the files come from.
    pub emulator: String,
    /// Location id.
    pub location: String,
    /// `per_game` or `shared`.
    pub kind: String,
    /// Platform id.
    pub platform: String,
    /// Title of the game, for a per-game scope.
    #[serde(default)]
    pub title: Option<String>,
    /// Unix seconds of the export.
    pub created: i64,
    /// The files.
    pub files: Vec<ManifestFile>,
}

impl Manifest {
    /// A manifest for `files` with the identity of the scope.
    pub fn new(
        emulator: &str,
        location: &str,
        kind: &str,
        platform: &str,
        files: &[FileRecord],
    ) -> Manifest {
        Manifest {
            format: FORMAT.to_string(),
            version: VERSION,
            emulator: emulator.to_string(),
            location: location.to_string(),
            kind: kind.to_string(),
            platform: platform.to_string(),
            title: None,
            created: 0,
            files: files
                .iter()
                .map(|f| ManifestFile {
                    path: f.path.clone(),
                    size: f.size,
                    sha256: f.sha256.clone(),
                })
                .collect(),
        }
    }
}

/// Whether a path from outside is a relative path that stays under its folder.
pub fn safe_rel(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= MAX_PATH_BYTES
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// Writes the ZIP of `manifest` and its files (from `blobs`) to the local file `dest`.
pub fn export_zip(blobs: &BlobStore, manifest: &Manifest, dest: &Path) -> Result<(), SaveError> {
    let mut zip = ZipWriter::new(File::create(dest)?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let json = serde_json::to_vec_pretty(manifest).map_err(|_| SaveError::Io)?;
    zip.start_file(MANIFEST_NAME, options)
        .map_err(|_| SaveError::Io)?;
    zip.write_all(&json)?;
    for f in &manifest.files {
        zip.start_file(format!("{FILES_PREFIX}{}", f.path), options)
            .map_err(|_| SaveError::Io)?;
        std::io::copy(&mut blobs.open_blob(&f.sha256)?, &mut zip)?;
    }
    zip.finish().map_err(|_| SaveError::Io)?;
    Ok(())
}

/// Writes the files of a snapshot, with their folders, under `dest_dir` through `access`.
pub fn export_raw(
    access: &dyn FileAccess,
    blobs: &BlobStore,
    dest_dir: &str,
    files: &[FileRecord],
) -> Result<(), SaveError> {
    for f in files {
        let mut blob = blobs.open_blob(&f.sha256)?;
        access
            .write(&format!("{dest_dir}/{}", f.path), &mut blob, f.mtime_ms)
            .map_err(|_| SaveError::WriteFailed)?;
    }
    Ok(())
}

/// What an import read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The manifest of the ZIP (`None` for raw files).
    pub manifest: Option<Manifest>,
    /// The files, now in the store.
    pub files: Vec<FileRecord>,
}

/// Reads the ZIP at `path` into the store. Every check of the spec runs before a file is trusted:
/// the manifest, the names of all the entries, the limits, then the hash of each file.
pub fn import_zip(blobs: &BlobStore, path: &Path) -> Result<Imported, SaveError> {
    let mut zip = ZipArchive::new(File::open(path)?).map_err(|_| SaveError::NotASavesZip)?;
    let manifest = read_manifest(&mut zip)?;
    check_manifest(&manifest)?;
    check_entry_names(&zip, &manifest)?;
    let mut budget = cfg::MAX_IMPORT_BYTES;
    let mut files = Vec::with_capacity(manifest.files.len());
    for f in &manifest.files {
        let entry = zip
            .by_name(&format!("{FILES_PREFIX}{}", f.path))
            .map_err(|_| SaveError::NotASavesZip)?;
        let stored = blobs.ingest(&mut entry.take(budget + 1))?;
        if stored.size > budget {
            return Err(SaveError::ImportTooLarge);
        }
        budget -= stored.size;
        if stored.sha256 != f.sha256 || stored.size != f.size {
            return Err(SaveError::HashMismatch);
        }
        files.push(FileRecord {
            path: f.path.clone(),
            size: stored.size,
            sha256: stored.sha256,
            mtime_ms: 0,
        });
    }
    Ok(Imported {
        manifest: Some(manifest),
        files,
    })
}

/// Reads and parses `zlsaves.json`.
fn read_manifest(zip: &mut ZipArchive<File>) -> Result<Manifest, SaveError> {
    let entry = zip
        .by_name(MANIFEST_NAME)
        .map_err(|_| SaveError::NotASavesZip)?;
    if entry.size() > cfg::MAX_IMPORT_MANIFEST_BYTES {
        return Err(SaveError::ImportTooLarge);
    }
    let mut text = Vec::new();
    entry
        .take(cfg::MAX_IMPORT_MANIFEST_BYTES + 1)
        .read_to_end(&mut text)
        .map_err(|_| SaveError::NotASavesZip)?;
    if text.len() as u64 > cfg::MAX_IMPORT_MANIFEST_BYTES {
        return Err(SaveError::ImportTooLarge);
    }
    serde_json::from_slice(&text).map_err(|_| SaveError::NotASavesZip)
}

/// Checks the declarations of the manifest: format, limits, safe and distinct paths, hashes.
fn check_manifest(m: &Manifest) -> Result<(), SaveError> {
    if m.format != FORMAT || m.version != VERSION {
        return Err(SaveError::NotASavesZip);
    }
    if m.files.len() > cfg::MAX_IMPORT_FILES {
        return Err(SaveError::ImportTooLarge);
    }
    let declared: u64 = m.files.iter().map(|f| f.size).fold(0, u64::saturating_add);
    if declared > cfg::MAX_IMPORT_BYTES {
        return Err(SaveError::ImportTooLarge);
    }
    let mut seen = HashSet::new();
    for f in &m.files {
        if !safe_rel(&f.path) || !seen.insert(f.path.to_ascii_lowercase()) {
            return Err(SaveError::UnsafePath);
        }
        if !is_sha256(&f.sha256) {
            return Err(SaveError::NotASavesZip);
        }
    }
    Ok(())
}

/// Every file entry of the ZIP is the manifest or a safe path under `files/`.
fn check_entry_names(zip: &ZipArchive<File>, m: &Manifest) -> Result<(), SaveError> {
    let declared: HashSet<&str> = m.files.iter().map(|f| f.path.as_str()).collect();
    for name in zip.file_names().filter(|n| !n.ends_with('/')) {
        if name == MANIFEST_NAME {
            continue;
        }
        match name.strip_prefix(FILES_PREFIX) {
            Some(rel) if safe_rel(rel) && declared.contains(rel) => {}
            _ => return Err(SaveError::UnsafePath),
        }
    }
    Ok(())
}

/// Reads a file, or every regular file of a folder, from the app's own storage into the store.
/// A single file is recorded under its name; a folder keeps its structure.
pub fn import_raw(blobs: &BlobStore, path: &Path) -> Result<Imported, SaveError> {
    let mut found: Vec<(String, std::path::PathBuf)> = Vec::new();
    if path.is_file() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(SaveError::UnsafePath)?;
        found.push((name.to_string(), path.to_path_buf()));
    } else {
        collect(path, "", 0, &mut found)?;
    }
    let mut files = Vec::with_capacity(found.len());
    let mut budget = cfg::MAX_IMPORT_BYTES;
    for (rel, file) in found {
        if !safe_rel(&rel) {
            return Err(SaveError::UnsafePath);
        }
        let mtime_ms = mtime_of(&file);
        let stored = blobs.ingest(&mut File::open(&file)?.take(budget + 1))?;
        if stored.size > budget {
            return Err(SaveError::ImportTooLarge);
        }
        budget -= stored.size;
        files.push(FileRecord {
            path: rel,
            size: stored.size,
            sha256: stored.sha256,
            mtime_ms,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Imported {
        manifest: None,
        files,
    })
}

/// Modification time of a local file, Unix milliseconds, 0 when unknown.
fn mtime_of(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

/// Collects the regular files under `dir` (links are skipped), within the limits of an import.
fn collect(
    dir: &Path,
    rel: &str,
    depth: usize,
    out: &mut Vec<(String, std::path::PathBuf)>,
) -> Result<(), SaveError> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let kind = item.file_type()?;
        if kind.is_dir() && depth < cfg::MAX_WALK_DEPTH {
            collect(&item.path(), &path, depth + 1, out)?;
        } else if kind.is_file() {
            out.push((path, item.path()));
        }
        if out.len() > cfg::MAX_IMPORT_FILES {
            return Err(SaveError::ImportTooLarge);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;
    use crate::access::LocalFs;
    use crate::locate::Found;
    use crate::snapshot::capture;

    /// A folder with two files, a store, and the capture.
    fn setup() -> Result<(tempfile::TempDir, BlobStore, Vec<FileRecord>), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("emu");
        fs::create_dir_all(root.join("sub"))?;
        fs::write(root.join("a.sav"), b"first")?;
        fs::write(root.join("sub/b.sav"), b"second")?;
        let blobs = BlobStore::open(&dir.path().join("store"))?;
        let found = vec![
            Found {
                rel: "a.sav".into(),
                size: 5,
                mtime_ms: 1000,
            },
            Found {
                rel: "sub/b.sav".into(),
                size: 6,
                mtime_ms: 2000,
            },
        ];
        let files = capture(&LocalFs::new("/s"), &blobs, &root.to_string_lossy(), &found)?.files;
        Ok((dir, blobs, files))
    }

    /// Writes a ZIP with the given entries.
    fn zip_of(path: &Path, entries: &[(&str, &[u8])]) -> Result<(), Box<dyn Error>> {
        let mut zip = ZipWriter::new(File::create(path)?);
        for (name, data) in entries {
            zip.start_file(*name, SimpleFileOptions::default())?;
            zip.write_all(data)?;
        }
        zip.finish()?;
        Ok(())
    }

    #[test]
    fn a_zip_round_trips_into_a_fresh_store() -> Result<(), Box<dyn Error>> {
        let (dir, blobs, files) = setup()?;
        let manifest = Manifest::new("retroarch", "saves", "per_game", "snes", &files);
        let zip = dir.path().join("out.zip");
        export_zip(&blobs, &manifest, &zip)?;
        let other = BlobStore::open(&dir.path().join("store2"))?;
        let imported = import_zip(&other, &zip)?;
        assert_eq!(
            imported.manifest.as_ref().map(|m| m.emulator.as_str()),
            Some("retroarch")
        );
        let paths: Vec<&str> = imported.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["a.sav", "sub/b.sav"]);
        for f in &imported.files {
            other.verify(&f.sha256)?;
        }
        Ok(())
    }

    #[test]
    fn a_manifest_that_lies_about_a_hash_is_refused() -> Result<(), Box<dyn Error>> {
        let (dir, blobs, files) = setup()?;
        let mut manifest = Manifest::new("e", "l", "shared", "p", &files);
        manifest.files[0].sha256 = "0".repeat(64);
        let zip = dir.path().join("bad.zip");
        export_zip_unchecked(&blobs, &manifest, &files, &zip)?;
        assert_eq!(import_zip(&blobs, &zip), Err(SaveError::HashMismatch));
        Ok(())
    }

    /// Writes a ZIP with the manifest as given and the real contents of `files`.
    fn export_zip_unchecked(
        blobs: &BlobStore,
        m: &Manifest,
        files: &[FileRecord],
        dest: &Path,
    ) -> Result<(), Box<dyn Error>> {
        let json = serde_json::to_vec(m)?;
        let mut entries: Vec<(String, Vec<u8>)> = vec![(MANIFEST_NAME.into(), json)];
        for f in files {
            let mut data = Vec::new();
            blobs.open_blob(&f.sha256)?.read_to_end(&mut data)?;
            entries.push((format!("files/{}", f.path), data));
        }
        let refs: Vec<(&str, &[u8])> = entries
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        zip_of(dest, &refs)
    }

    #[test]
    fn hostile_zips_are_refused_with_their_codes() -> Result<(), Box<dyn Error>> {
        let (dir, blobs, files) = setup()?;
        let good = Manifest::new("e", "l", "shared", "p", &files);
        let json = serde_json::to_vec(&good)?;
        let z = dir.path().join("z.zip");
        // Not ours at all.
        zip_of(&z, &[("readme.txt", b"hi")])?;
        assert_eq!(import_zip(&blobs, &z), Err(SaveError::NotASavesZip));
        // Not a zip.
        fs::write(&z, b"plain")?;
        assert_eq!(import_zip(&blobs, &z), Err(SaveError::NotASavesZip));
        // A traversal in the manifest.
        let mut evil = good.clone();
        evil.files[0].path = "../../x".into();
        zip_of(&z, &[(MANIFEST_NAME, &serde_json::to_vec(&evil)?)])?;
        assert_eq!(import_zip(&blobs, &z), Err(SaveError::UnsafePath));
        // An entry outside files/.
        zip_of(&z, &[(MANIFEST_NAME, &json), ("evil.sh", b"x")])?;
        assert_eq!(import_zip(&blobs, &z), Err(SaveError::UnsafePath));
        // Two names that differ only by case.
        let mut dup = good.clone();
        dup.files[1].path = "A.SAV".into();
        zip_of(&z, &[(MANIFEST_NAME, &serde_json::to_vec(&dup)?)])?;
        assert_eq!(import_zip(&blobs, &z), Err(SaveError::UnsafePath));
        // A manifest of another format.
        let mut other = good;
        other.format = "x".into();
        zip_of(&z, &[(MANIFEST_NAME, &serde_json::to_vec(&other)?)])?;
        assert_eq!(import_zip(&blobs, &z), Err(SaveError::NotASavesZip));
        Ok(())
    }

    #[test]
    fn raw_files_are_imported_with_their_structure_and_exported_back() -> Result<(), Box<dyn Error>>
    {
        let (dir, blobs, files) = setup()?;
        let out = dir.path().join("raw");
        export_raw(&LocalFs::new("/s"), &blobs, &out.to_string_lossy(), &files)?;
        assert_eq!(fs::read(out.join("sub/b.sav"))?, b"second");
        let imported = import_raw(&blobs, &out)?;
        assert_eq!(imported.manifest, None);
        assert_eq!(imported.files.len(), 2);
        assert_eq!(imported.files[1].path, "sub/b.sav");
        let single = import_raw(&blobs, &out.join("a.sav"))?;
        assert_eq!(single.files[0].path, "a.sav");
        assert_eq!(single.files[0].sha256, files[0].sha256);
        Ok(())
    }

    #[test]
    fn safe_paths_are_relative_and_clean() {
        assert!(safe_rel("a/b.sav"));
        assert!(safe_rel("Wii/title/00010000/x"));
        for bad in [
            "", "/a", "a/../b", "..", "a//b", "a\\b", "a/./b", "a\u{0}b", "a/",
        ] {
            assert!(!safe_rel(bad), "{bad:?}");
        }
    }
}
