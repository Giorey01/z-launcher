//! Synchronous HTTP client interface and response models.

use std::collections::HashMap;
use std::path::Path;

use crate::error::HttpError;

/// An HTTP response payload received from a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code (e.g. 200, 404, 429).
    pub status: u16,
    /// Response body as a UTF-8 text string.
    pub body: String,
    /// HTTP response headers with lower-cased keys.
    pub headers: HashMap<String, String>,
}

impl HttpResponse {
    /// Returns the value of a header, matching case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Returns `true` if the HTTP status code is 2xx.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// Synchronous HTTP client trait for executing requests.
pub trait HttpClient: Send + Sync {
    /// Performs a GET request and returns the decoded text response.
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, HttpError>;

    /// Performs a GET request and returns the raw response bytes.
    fn get_bytes(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>, HttpError>;

    /// Downloads `url` into the file `dest` (written as `dest.part` and renamed at the end) and
    /// returns its size. For files too big to hold in memory: the real client streams the body
    /// to disk and resumes a stopped download; this default reads the body whole.
    fn get_to_file(
        &self,
        url: &str,
        dest: &Path,
        headers: &[(&str, &str)],
    ) -> Result<u64, HttpError> {
        let bytes = self.get_bytes(url, headers)?;
        let io = |e: std::io::Error| HttpError::Io(e.to_string());
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let mut part = dest.as_os_str().to_owned();
        part.push(".part");
        std::fs::write(&part, &bytes).map_err(io)?;
        std::fs::rename(&part, dest).map_err(io)?;
        Ok(bytes.len() as u64)
    }

    /// Performs a POST request with a JSON body and returns the text response, whatever its
    /// status (the caller decides what a 429 or a 403 means). Never retried: the caller owns
    /// the pacing.
    fn post_json(
        &self,
        url: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse, HttpError>;
}
