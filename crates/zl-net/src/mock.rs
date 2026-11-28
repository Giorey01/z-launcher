//! Mock HTTP client for offline fixture testing.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::client::{HttpClient, HttpResponse};
use crate::error::HttpError;

/// Recorded response mapping for the mock client.
struct RegisteredResponse {
    /// HTTP status code.
    status: u16,
    /// Response body string.
    body: String,
    /// Response headers.
    headers: HashMap<String, String>,
}

/// One request the mock received, kept for tests to inspect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedRequest {
    /// `GET` or `POST`.
    pub method: &'static str,
    /// The URL asked.
    pub url: String,
    /// The headers sent, as given.
    pub headers: Vec<(String, String)>,
    /// The body of a POST, empty for a GET.
    pub body: String,
}

impl RecordedRequest {
    /// The value of a header sent with the request, matching the name case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Offline HTTP client that responds using registered fixtures.
#[derive(Default)]
pub struct MockHttpClient {
    /// Exact and prefix URL mappings to mock responses.
    responses: Mutex<HashMap<String, RegisteredResponse>>,
    /// Recorded URLs requested during tests.
    history: Mutex<Vec<String>>,
    /// Every request in full, in order.
    log: Mutex<Vec<RecordedRequest>>,
    /// The registered URLs that answer only to that exact URL, not to the longer ones that
    /// contain it (a folder listing and the files in the folder).
    exact: Mutex<std::collections::HashSet<String>>,
    /// Binary bodies (a zip) served to `get_bytes` and `get_to_file`, by URL or pattern.
    blobs: Mutex<HashMap<String, Vec<u8>>>,
    /// Answers handed out one per request for a URL, the last one repeating.
    sequences: Mutex<HashMap<String, Vec<(u16, String)>>>,
}

impl MockHttpClient {
    /// Creates a new empty mock client.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a success response with status 200 for a given URL or pattern.
    pub fn register(&self, url_or_pattern: &str, body: &str) {
        self.register_status(url_or_pattern, 200, body);
    }

    /// Registers a response with a specific status code and body.
    pub fn register_status(&self, url_or_pattern: &str, status: u16, body: &str) {
        let mut map = self.responses.lock().unwrap_or_else(|e| e.into_inner());
        map.insert(
            url_or_pattern.to_string(),
            RegisteredResponse {
                status,
                body: body.to_string(),
                headers: HashMap::new(),
            },
        );
    }

    /// Registers a response with a status, a body and response headers (an `ETag`, a rate-limit
    /// count) for a URL or pattern.
    pub fn register_with_headers(
        &self,
        url_or_pattern: &str,
        status: u16,
        body: &str,
        headers: &[(&str, &str)],
    ) {
        let mut map = self.responses.lock().unwrap_or_else(|e| e.into_inner());
        let headers = headers
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
            .collect();
        map.insert(
            url_or_pattern.to_string(),
            RegisteredResponse {
                status,
                body: body.to_string(),
                headers,
            },
        );
    }

    /// Registers a success response with status 200 for exactly `url`: a longer URL that contains
    /// it is not answered by it.
    pub fn register_exact(&self, url: &str, body: &str) {
        self.register(url, body);
        let mut exact = self.exact.lock().unwrap_or_else(|e| e.into_inner());
        exact.insert(url.to_string());
    }

    /// Registers a binary body, answered with status 200 to `get_bytes` (and so to the downloads
    /// to a file) of a URL that contains `url_or_pattern`; the longest pattern wins.
    pub fn register_bytes(&self, url_or_pattern: &str, body: &[u8]) {
        let mut map = self.blobs.lock().unwrap_or_else(|e| e.into_inner());
        map.insert(url_or_pattern.to_string(), body.to_vec());
    }

    /// The binary body registered for `url`, if one is.
    fn blob_for(&self, url: &str) -> Option<Vec<u8>> {
        let map = self.blobs.lock().unwrap_or_else(|e| e.into_inner());
        map.iter()
            .filter(|(pat, _)| url.contains(pat.as_str()))
            .max_by_key(|(pat, _)| pat.len())
            .map(|(_, body)| body.clone())
    }

    /// Registers several answers for a URL, handed out one per request; the last one repeats.
    pub fn register_sequence(&self, url_or_pattern: &str, answers: &[(u16, &str)]) {
        let mut map = self.sequences.lock().unwrap_or_else(|e| e.into_inner());
        let list = answers.iter().rev().map(|(s, b)| (*s, b.to_string()));
        map.insert(url_or_pattern.to_string(), list.collect());
    }

    /// Every request received, in order, with its headers and body.
    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The next answer of the sequence registered under `pattern`, if there is one.
    fn next_in_sequence(&self, pattern: &str) -> Option<(u16, String)> {
        let mut map = self.sequences.lock().unwrap_or_else(|e| e.into_inner());
        let list = map.get_mut(pattern)?;
        if list.len() > 1 {
            list.pop()
        } else {
            list.last().cloned()
        }
    }

    /// The registered pattern an URL falls under: the URL itself, else the longest pattern it
    /// contains, so `/api/x/init` wins over `/api/x`.
    fn pattern_for(&self, url: &str) -> Option<String> {
        let responses = self.responses.lock().unwrap_or_else(|e| e.into_inner());
        let sequences = self.sequences.lock().unwrap_or_else(|e| e.into_inner());
        let exact = self.exact.lock().unwrap_or_else(|e| e.into_inner());
        responses
            .keys()
            .chain(sequences.keys())
            .filter(|pat| {
                if exact.contains(pat.as_str()) {
                    url == pat.as_str()
                } else {
                    url.contains(pat.as_str())
                }
            })
            .max_by_key(|pat| pat.len())
            .cloned()
    }

    /// Records a request and answers it.
    fn answer(&self, request: RecordedRequest) -> Result<HttpResponse, HttpError> {
        let url = request.url.clone();
        self.history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(url.clone());
        self.log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(request);
        let Some(pattern) = self.pattern_for(&url) else {
            return Err(HttpError::Status(404));
        };
        if let Some((status, body)) = self.next_in_sequence(&pattern) {
            return Ok(HttpResponse {
                status,
                body,
                headers: HashMap::new(),
            });
        }
        let map = self.responses.lock().unwrap_or_else(|e| e.into_inner());
        let Some(resp) = map.get(&pattern) else {
            return Err(HttpError::Status(404));
        };
        Ok(HttpResponse {
            status: resp.status,
            body: resp.body.clone(),
            headers: resp.headers.clone(),
        })
    }

    /// Returns the history of requested URLs.
    pub fn requested_urls(&self) -> Vec<String> {
        self.history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl HttpClient for MockHttpClient {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<HttpResponse, HttpError> {
        self.answer(RecordedRequest {
            method: "GET",
            url: url.to_string(),
            headers: own(headers),
            body: String::new(),
        })
    }

    fn post_json(
        &self,
        url: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse, HttpError> {
        self.answer(RecordedRequest {
            method: "POST",
            url: url.to_string(),
            headers: own(headers),
            body: body.to_string(),
        })
    }

    fn get_bytes(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>, HttpError> {
        if let Some(body) = self.blob_for(url) {
            self.answer(RecordedRequest {
                method: "GET",
                url: url.to_string(),
                headers: own(headers),
                body: String::new(),
            })
            .ok();
            return Ok(body);
        }
        let resp = self.get(url, headers)?;
        if !resp.is_success() {
            return Err(HttpError::Status(resp.status));
        }
        Ok(resp.body.into_bytes())
    }
}

/// The headers of a call as owned pairs.
fn own(headers: &[(&str, &str)]) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
