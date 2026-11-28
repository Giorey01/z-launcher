//! Getting the APK of a release into the app's cache folder and proving it is the one the source
//! published: the file is named after the package and the version, verified against the SHA-256
//! the source gave (when it gave one) and the older APKs of the same package are removed. The
//! transfer itself is handed in, so the app can show progress and stop it.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ring::digest::{Context, SHA256};
use zl_config::emulators::DOWNLOAD_DIR_NAME;
use zl_net::HttpError;

use crate::model::LatestRelease;

/// Why an APK could not be fetched.
#[derive(Debug)]
pub enum ApkError {
    /// The transfer failed (the network, the server, a stop requested by the user).
    Transfer(HttpError),
    /// The file arrived but is not the one the source published: it was removed.
    ChecksumMismatch,
    /// A file or folder could not be read or written.
    Io(String),
}

/// A file error as an [`ApkError::Io`].
fn io_error(e: io::Error) -> ApkError {
    ApkError::Io(e.to_string())
}

/// The folder of the downloaded APKs inside the app's cache folder.
pub fn apk_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join(DOWNLOAD_DIR_NAME)
}

/// `text` with every character that is not a letter, a digit, `.`, `_` or `-` replaced by `_`:
/// safe in a file name whatever the data says.
fn clean(text: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    text.chars()
        .map(|c| if safe(c) { c } else { '_' })
        .collect()
}

/// The SHA-256 of a file as 64 lowercase hex digits.
fn sha256_of_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut context = Context::new(&SHA256);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        context.update(&buf[..n]);
    }
    let digest = context.finish();
    Ok(digest.as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

/// Brings the APK of `latest` into `dir` (`apk_dir`), named after `package` and the version,
/// calling `transfer(url, path)` to download it; the path of the file. A file already there whose
/// checksum matches is used as it is. A file whose checksum does not match is deleted. When the
/// APK is in place, the older ones of `package` are removed.
pub fn fetch_apk(
    dir: &Path,
    package: &str,
    latest: &LatestRelease,
    transfer: impl FnOnce(&str, &Path) -> Result<u64, HttpError>,
) -> Result<PathBuf, ApkError> {
    std::fs::create_dir_all(dir).map_err(io_error)?;
    let name = format!("{}-{}.apk", clean(package), clean(&latest.version));
    let dest = dir.join(&name);
    let expected = latest.sha256.as_deref();
    if expected.is_some_and(|e| sha256_of_file(&dest).is_ok_and(|actual| actual == e)) {
        prune(dir, package, &name);
        return Ok(dest);
    }
    transfer(&latest.download_url, &dest).map_err(ApkError::Transfer)?;
    if let Some(expected) = expected {
        let actual = sha256_of_file(&dest).map_err(io_error)?;
        if actual != expected {
            let _ = std::fs::remove_file(&dest);
            return Err(ApkError::ChecksumMismatch);
        }
    }
    prune(dir, package, &name);
    Ok(dest)
}

/// Removes the files of `package` in `dir` other than `keep` (older versions, half downloads).
fn prune(dir: &Path, package: &str, keep: &str) {
    let prefix = format!("{}-", clean(package));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if file.starts_with(&prefix) && !file.starts_with(keep) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests;
