//! The HowLongToBeat client: the search endpoint is read from the site's own scripts,
//! `GET <path>/init` gives a token sent back as `x-auth-token` (plus the honeypot headers), and
//! `POST <path>` searches. A refused token or a moved endpoint discovers both again, once; a 429
//! pauses every search for a while.
//!
//! The client is gentle on purpose: one request at a time, never closer than the configured gap
//! to the previous one, and nothing at all while a 429 pause lasts.

use std::time::{Duration, Instant};

use zl_config::hltb as cfg;
use zl_net::{HttpClient, HttpError, HttpResponse};

use super::choose::{choose, Choice};
use super::{auth, chunk_scripts, search_body, search_path, Found, HltbAuth, HltbItem};
use crate::error::MetaError;

/// The timings of a client, so tests can run without waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pacing {
    /// Minimum time between two requests.
    pub gap: Duration,
    /// How long searches stay off after a 429.
    pub rate_limit_pause: Duration,
}

impl Default for Pacing {
    /// The values of `zl-config`.
    fn default() -> Self {
        Self {
            gap: Duration::from_millis(cfg::HLTB_REQUEST_GAP_MS),
            rate_limit_pause: Duration::from_secs(cfg::HLTB_RATE_LIMIT_PAUSE_SECS),
        }
    }
}

/// The token fields a search sends; all `None` when the endpoint has no `/init`.
#[derive(Debug, Clone, Default)]
struct Credentials {
    /// `x-auth-token`.
    token: Option<String>,
    /// `x-hp-key`.
    hp_key: Option<String>,
    /// `x-hp-val`.
    hp_val: Option<String>,
}

impl From<&HltbAuth> for Credentials {
    /// The fields of a token.
    fn from(a: &HltbAuth) -> Self {
        Self {
            token: Some(a.token.clone()),
            hp_key: a.hp_key.clone(),
            hp_val: a.hp_val.clone(),
        }
    }
}

/// The endpoint and token the client holds, with when they were obtained.
#[derive(Default)]
struct State {
    /// The search path and its age.
    endpoint: Option<(String, Instant)>,
    /// The token, the path it was issued for, and its age.
    token: Option<(Credentials, String, Instant)>,
}

/// A HowLongToBeat client for one base URL.
pub struct HltbClient<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// Site base URL, without a trailing slash.
    base: String,
    /// The timings.
    pacing: Pacing,
    /// Endpoint and token.
    state: State,
    /// When the last request went out.
    last_request: Option<Instant>,
    /// After a 429 nothing goes out until this instant.
    paused_until: Option<Instant>,
}

impl<'a> HltbClient<'a> {
    /// A client for `base` (the real site, or a fake one in tests).
    pub fn new(http: &'a dyn HttpClient, base: &str, pacing: Pacing) -> Self {
        Self {
            http,
            base: base.trim_end_matches('/').to_string(),
            pacing,
            state: State::default(),
            last_request: None,
            paused_until: None,
        }
    }

    /// How long until searches are allowed again after a 429 (zero when they are).
    pub fn pause_left(&self) -> Duration {
        self.paused_until.map_or(Duration::ZERO, |t| {
            t.saturating_duration_since(Instant::now())
        })
    }

    /// The game of `title` among the site's results, preferring the entry on `platform`.
    /// "Nothing found" and "ambiguous" are answers; errors are not: a 429 pauses every search
    /// ([`MetaError::RateLimited`], also while the pause lasts), the rest is for the caller.
    pub fn lookup(&mut self, title: &str, platform: Option<&str>) -> Result<Choice, MetaError> {
        if title.trim().is_empty() {
            return Ok(Choice::NoMatch);
        }
        if !self.pause_left().is_zero() {
            return Err(MetaError::RateLimited);
        }
        let items = match self.post(title, false) {
            Err(MetaError::Status(c)) if cfg::HLTB_REDISCOVER_STATUSES.contains(&c) => {
                self.post(title, true)?
            }
            other => other?,
        };
        Ok(choose(&items, title, platform))
    }

    /// An absolute URL for a site path (or a URL already absolute).
    fn absolute(&self, path: &str) -> String {
        if path.starts_with("http") {
            path.to_string()
        } else {
            format!("{}/{}", self.base, path.trim_start_matches('/'))
        }
    }

    /// Waits until the gap since the previous request has passed, then marks "now".
    fn throttle(&mut self) {
        if let Some(last) = self.last_request {
            let wait = self.pacing.gap.saturating_sub(last.elapsed());
            if !wait.is_zero() {
                std::thread::sleep(wait);
            }
        }
        self.last_request = Some(Instant::now());
    }

    /// The headers every request carries.
    fn base_headers(&self) -> Vec<(String, String)> {
        vec![
            ("User-Agent".into(), cfg::HLTB_USER_AGENT.into()),
            ("Origin".into(), self.base.clone()),
            ("Referer".into(), format!("{}/", self.base)),
        ]
    }

    /// The body of an answer, or the error of its status (a 429 also starts the pause).
    fn checked(&mut self, answer: Result<HttpResponse, HttpError>) -> Result<String, MetaError> {
        let resp = match answer {
            Ok(r) => r,
            Err(HttpError::Status(c)) => return Err(self.status_error(c)),
            Err(e) => return Err(MetaError::Network(e.to_string())),
        };
        if resp.is_success() {
            Ok(resp.body)
        } else {
            Err(self.status_error(resp.status))
        }
    }

    /// The error of a status; a 429 also starts the pause.
    fn status_error(&mut self, status: u16) -> MetaError {
        if status == 429 {
            self.paused_until = Some(Instant::now() + self.pacing.rate_limit_pause);
            return MetaError::RateLimited;
        }
        MetaError::Status(status)
    }

    /// A GET with the site's headers, as text.
    fn get_text(&mut self, url: &str) -> Result<String, MetaError> {
        self.throttle();
        let owned = self.base_headers();
        let headers: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (&**k, &**v)).collect();
        let answer = self.http.get(&self.absolute(url), &headers);
        self.checked(answer)
    }

    /// One search request; `refresh` discovers the endpoint and token again.
    fn post(&mut self, title: &str, refresh: bool) -> Result<Vec<HltbItem>, MetaError> {
        let path = self.search_path(refresh);
        let creds = self.credentials(&path, refresh)?;
        let hp = creds
            .hp_key
            .as_deref()
            .map(|k| (k, creds.hp_val.as_deref().unwrap_or("")));
        let mut owned = self.base_headers();
        if let Some(t) = &creds.token {
            owned.push(("x-auth-token".into(), t.clone()));
        }
        if let Some((k, v)) = hp {
            owned.push(("x-hp-key".into(), k.into()));
            owned.push(("x-hp-val".into(), v.into()));
        }
        let headers: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (&**k, &**v)).collect();
        self.throttle();
        let answer = self
            .http
            .post_json(&self.absolute(&path), &search_body(title, hp), &headers);
        let text = self.checked(answer)?;
        Ok(items_of(&text))
    }

    /// The search path: the remembered one while fresh, else discovered (the fallback path when
    /// the site shows none).
    fn search_path(&mut self, refresh: bool) -> String {
        let ttl = Duration::from_secs(cfg::HLTB_ENDPOINT_TTL_SECS);
        if let Some((p, at)) = &self.state.endpoint {
            if !refresh && at.elapsed() < ttl {
                return p.clone();
            }
        }
        let path = self
            .discover()
            .unwrap_or_else(|| cfg::HLTB_FALLBACK_PATH.to_string());
        self.state.endpoint = Some((path.clone(), Instant::now()));
        path
    }

    /// The home page's Next.js chunks, one by one, until one shows the endpoint (a strong match
    /// wins over a weak one).
    fn discover(&mut self) -> Option<String> {
        let home = self.get_text("/").ok()?;
        let mut weak: Option<String> = None;
        for src in chunk_scripts(&home) {
            let js = self.get_text(&src).unwrap_or_default();
            let Some(Found { path, strong }) = search_path(&js) else {
                continue;
            };
            if strong {
                return Some(path);
            }
            weak.get_or_insert(path);
        }
        weak
    }

    /// The token for `path`: the remembered one while fresh, else from `<path>/init`. An endpoint
    /// without `/init` (404 or 405) is searched without a token.
    fn credentials(&mut self, path: &str, refresh: bool) -> Result<Credentials, MetaError> {
        let ttl = Duration::from_secs(cfg::HLTB_TOKEN_TTL_SECS);
        if let Some((c, p, at)) = &self.state.token {
            if !refresh && p == path && at.elapsed() < ttl {
                return Ok(c.clone());
            }
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let text = match self.get_text(&format!("{path}/init?t={stamp}")) {
            Ok(t) => t,
            Err(MetaError::Status(404 | 405)) => return Ok(Credentials::default()),
            Err(e) => return Err(e),
        };
        let found = parse_auth(&text).ok_or(MetaError::NoToken)?;
        let creds = Credentials::from(&found);
        self.state.token = Some((creds.clone(), path.to_string(), Instant::now()));
        Ok(creds)
    }
}

/// The results of a search answer (`{"data": [...]}`); anything else is "no results".
fn items_of(text: &str) -> Vec<HltbItem> {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let data = value.get("data").cloned().unwrap_or_default();
    serde_json::from_value(data).unwrap_or_default()
}

/// The token of an `/init` answer: its fields in order, values as text (non-text values are
/// `None`).
fn parse_auth(text: &str) -> Option<HltbAuth> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let fields: Vec<(String, Option<String>)> = value
        .as_object()?
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().map(str::to_string)))
        .collect();
    auth(&fields)
}
