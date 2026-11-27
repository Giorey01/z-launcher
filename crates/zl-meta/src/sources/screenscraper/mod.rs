//! ScreenScraper (API v2, `jeuInfos.php`): finds a game by the digests of its ROM, its file name
//! and its system, and returns its texts and the addresses of its art.
//!
//! Two sets of credentials go with every request: the developer's (`devid`, `devpassword`,
//! `softname`), which a build supplies and the repository never holds, and the user's own account
//! (`ssid`, `sspassword`), which sets the daily quota. The answer is read by [`parse`]; a refused
//! account, a refused developer, a closed service and a used-up quota each become their own
//! error so the caller stops instead of asking game after game. Retries with backoff for busy
//! answers (429, 5xx) are the transport's (`zl-net`).

pub mod parse;
pub mod systems;

use zl_config::{media as media_cfg, screenscraper as cfg};
use zl_net::{HttpClient, HttpError};

use crate::error::MetaError;
use crate::sources::steamgriddb::encode_segment;
pub use parse::{Answer, Failure, Game, Quota};

/// Identifier of the source in errors and in the lookup records.
const SCRAPER_ID: &str = "screenscraper";

/// The credentials of the developer of the build, given by ScreenScraper to each application.
#[derive(Clone, PartialEq, Eq)]
pub struct Developer {
    /// `devid`.
    pub id: String,
    /// `devpassword`.
    pub password: String,
    /// `softname`: the name the application announces.
    pub software: String,
}

impl Developer {
    /// The credentials, or `None` when any of the three is blank (a build without them).
    pub fn new(id: &str, password: &str, software: &str) -> Option<Developer> {
        let (id, password, software) = (id.trim(), password.trim(), software.trim());
        if id.is_empty() || password.is_empty() || software.is_empty() {
            return None;
        }
        Some(Developer {
            id: id.into(),
            password: password.into(),
            software: software.into(),
        })
    }
}

/// The user's own ScreenScraper account.
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    /// `ssid`: the user name.
    pub user: String,
    /// `sspassword`.
    pub password: String,
}

/// What is asked about one game.
#[derive(Debug, Clone, Copy, Default)]
pub struct Query<'a> {
    /// ScreenScraper system id of the platform, when known.
    pub system_id: Option<u32>,
    /// CRC32 of the file.
    pub crc32: Option<&'a str>,
    /// MD5 of the file.
    pub md5: Option<&'a str>,
    /// SHA1 of the file.
    pub sha1: Option<&'a str>,
    /// Size of the file in bytes.
    pub size: Option<u64>,
    /// Name of the file (with its extension).
    pub file_name: &'a str,
}

/// A client over any [`HttpClient`] (the real one, or a mock in tests).
pub struct ScreenScraper<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// The developer's credentials.
    developer: Developer,
    /// The user's account.
    account: Account,
    /// Language of the texts to prefer, two letters.
    language: String,
}

impl<'a> ScreenScraper<'a> {
    /// A client for `account`, asking texts in `language`.
    pub fn new(
        http: &'a dyn HttpClient,
        developer: &Developer,
        account: &Account,
        language: &str,
    ) -> Self {
        Self {
            http,
            developer: developer.clone(),
            account: account.clone(),
            language: language.trim().to_lowercase(),
        }
    }

    /// The limits of the account, which also proves the account is accepted.
    pub fn check_account(&self) -> Result<Quota, MetaError> {
        let url = format!("{}/ssuserInfos.php?{}", cfg::API_BASE, self.credentials());
        self.fetch(&url)?
            .quota
            .ok_or_else(|| MetaError::Parse("screenscraper_no_user".into()))
    }

    /// The game that fits `query`, with the account's limits as the answer states them.
    pub fn lookup(&self, query: &Query<'_>) -> Result<Answer, MetaError> {
        let mut params = vec![self.credentials(), "romtype=rom".to_string()];
        let mut add = |name: &str, value: Option<String>| {
            if let Some(v) = value {
                params.push(format!("{name}={}", encode_segment(&v)));
            }
        };
        add("systemeid", query.system_id.map(|n| n.to_string()));
        add("crc", query.crc32.map(str::to_string));
        add("md5", query.md5.map(str::to_string));
        add("sha1", query.sha1.map(str::to_string));
        add("romtaille", query.size.map(|n| n.to_string()));
        add(
            "romnom",
            Some(query.file_name.to_string()).filter(|n| !n.is_empty()),
        );
        let url = format!("{}/jeuInfos.php?{}", cfg::API_BASE, params.join("&"));
        self.fetch(&url)
    }

    /// Downloads a picture whose address came from an answer; refuses any other host.
    pub fn download(&self, url: &str) -> Result<Vec<u8>, MetaError> {
        if !on_media_host(url) {
            return Err(MetaError::Parse("screenscraper_media_host".into()));
        }
        let url = if url.contains("devid=") {
            url.to_string()
        } else {
            let joiner = if url.contains('?') { '&' } else { '?' };
            format!("{url}{joiner}{}", self.credentials())
        };
        let headers = [("User-Agent", media_cfg::HTTP_USER_AGENT)];
        self.http.get_bytes(&url, &headers).map_err(|e| match e {
            HttpError::Status(401) => error_of(Failure::BadCredentials),
            HttpError::Status(430 | 431) => error_of(Failure::QuotaExceeded),
            other => MetaError::Network(other.to_string()),
        })
    }

    /// The query parameters that identify the application and the user.
    fn credentials(&self) -> String {
        let (d, a) = (&self.developer, &self.account);
        format!(
            "devid={}&devpassword={}&softname={}&output=json&ssid={}&sspassword={}",
            encode_segment(&d.id),
            encode_segment(&d.password),
            encode_segment(&d.software),
            encode_segment(&a.user),
            encode_segment(&a.password)
        )
    }

    /// GETs an API address and reads the answer; a refusal becomes its own error.
    fn fetch(&self, url: &str) -> Result<Answer, MetaError> {
        let headers = [("User-Agent", media_cfg::HTTP_USER_AGENT)];
        let (status, body) = match self.http.get(url, &headers) {
            Ok(resp) => (resp.status, resp.body),
            Err(HttpError::Status(status)) => (status, String::new()),
            Err(other) => return Err(MetaError::Network(other.to_string())),
        };
        if (500..600).contains(&status) && status != 503 {
            return Err(MetaError::Network(format!("HTTP {status}")));
        }
        parse::parse_answer(status, &body, &self.language, cfg::FALLBACK_LANGUAGE).map_err(error_of)
    }
}

/// The error of a failed answer.
fn error_of(failure: Failure) -> MetaError {
    match failure {
        Failure::BadCredentials => MetaError::AuthRequired {
            scraper_id: SCRAPER_ID.into(),
        },
        Failure::QuotaExceeded => MetaError::QuotaExceeded {
            scraper_id: SCRAPER_ID.into(),
        },
        Failure::DeveloperRefused | Failure::Closed => MetaError::Unavailable {
            scraper_id: SCRAPER_ID.into(),
        },
        Failure::Unreadable => MetaError::Parse("screenscraper_unreadable".into()),
    }
}

/// Whether `url` is an HTTPS address on ScreenScraper's own hosts (checked on the host).
fn on_media_host(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?']).next().unwrap_or_default();
    host.ends_with(cfg::MEDIA_HOST_SUFFIX) || host == &cfg::MEDIA_HOST_SUFFIX[1..]
}
