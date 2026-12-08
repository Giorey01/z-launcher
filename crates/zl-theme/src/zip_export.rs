//! Writing a theme ZIP: folders of the data folder stored under the paths the importer reads
//! (`themes/<id>/`, `assets/<category>/<id>/`), plus small generated files.
//!
//! The archive is written beside the destination first and renamed at the end, so a failure
//! never leaves a half-written ZIP where the user asked for one.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::ThemeError;

/// A folder to store, and the path it takes inside the archive (`themes/wiive`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportFolder<'a> {
    /// The folder on disk.
    pub dir: &'a Path,
    /// Its path in the archive, without a trailing `/`.
    pub prefix: String,
}

/// Writes `folders` and the generated `files` (name in the archive, bytes) to the ZIP `dest`.
/// Symbolic links are skipped, as the importer refuses them. Returns the number of files stored.
pub fn export_zip(
    folders: &[ExportFolder<'_>],
    files: &[(&str, &[u8])],
    dest: &Path,
) -> Result<u32, ThemeError> {
    let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("theme");
    let partial = dest.with_file_name(format!(".{name}.partial"));
    let written = write_archive(folders, files, &partial);
    match written {
        Ok(count) => {
            fs::rename(&partial, dest)?;
            Ok(count)
        }
        Err(e) => {
            let _ = fs::remove_file(&partial);
            Err(e)
        }
    }
}

/// Writes the whole archive to `path`.
fn write_archive(
    folders: &[ExportFolder<'_>],
    files: &[(&str, &[u8])],
    path: &Path,
) -> Result<u32, ThemeError> {
    let mut zip = ZipWriter::new(File::create(path)?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut count = 0;
    for (name, bytes) in files {
        zip.start_file(*name, options)?;
        zip.write_all(bytes)?;
        count += 1;
    }
    for folder in folders {
        count += add_tree(&mut zip, options, folder.dir, &folder.prefix)?;
    }
    zip.finish()?;
    Ok(count)
}

/// Stores the files under `dir` as `<prefix>/<relative path>`, in name order so the same
/// folders always give the same archive.
fn add_tree(
    zip: &mut ZipWriter<File>,
    options: SimpleFileOptions,
    dir: &Path,
    prefix: &str,
) -> Result<u32, ThemeError> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<io::Result<_>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut count = 0;
    for entry in entries {
        let kind = entry.file_type()?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let inner = format!("{prefix}/{name}");
        if kind.is_dir() {
            count += add_tree(zip, options, &entry.path(), &inner)?;
        } else if kind.is_file() {
            zip.start_file(inner, options)?;
            io::copy(&mut File::open(entry.path())?, zip)?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::{export_zip, ExportFolder};
    use crate::import_zip;

    /// A theme folder written out comes back through the importer with the same files, and a
    /// generated file sits at the root.
    #[test]
    fn exported_folders_import_again() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let theme = tmp.path().join("src/wiive");
        std::fs::create_dir_all(theme.join("sounds"))?;
        std::fs::write(theme.join("theme.json"), br#"{"name":"Wiive"}"#)?;
        std::fs::write(theme.join("sounds/click.ogg"), b"ogg")?;
        let dest = tmp.path().join("out.zip");
        let folders = [ExportFolder {
            dir: &theme,
            prefix: "themes/wiive".to_string(),
        }];
        let count = export_zip(&folders, &[("extra.json", b"{}")], &dest)?;
        assert_eq!(count, 3);
        assert!(!tmp.path().join(".out.zip.partial").exists());
        let back = tmp.path().join("back");
        let roots = import_zip(&dest, &back)?;
        assert_eq!(roots, vec![back.join("themes/wiive")]);
        assert_eq!(
            std::fs::read(back.join("themes/wiive/sounds/click.ogg"))?,
            b"ogg"
        );
        assert_eq!(std::fs::read(back.join("extra.json"))?, b"{}");
        Ok(())
    }

    /// A folder that cannot be read fails the export and leaves nothing behind.
    #[test]
    fn a_failed_export_leaves_no_file() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let dest = tmp.path().join("out.zip");
        let missing = tmp.path().join("missing");
        let folders = [ExportFolder {
            dir: &missing,
            prefix: "themes/x".to_string(),
        }];
        assert!(export_zip(&folders, &[], &dest).is_err());
        assert!(!dest.exists());
        assert!(!tmp.path().join(".out.zip.partial").exists());
        Ok(())
    }
}
