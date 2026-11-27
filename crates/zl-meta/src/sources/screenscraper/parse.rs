//! The answer of ScreenScraper's `jeuInfos.php` and `ssuserInfos.php`, read into plain values.
//!
//! Pure: the status and the body go in, a game (or a reason it is not one) comes out. The facts
//! of the format live here, next to the parser: the answer is `{ "response": { "ssuser": {...},
//! "jeu": {...} } }`, numbers are written as strings, texts come as lists of `{ region | langue,
//! text }`, the rating is out of 20, and failures are plain French sentences with an HTTP status
//! (sometimes even a 200), so they are told apart by status and by a few words of the body.

use serde_json::Value;

/// Regions in the order a title, a date or a picture is taken from: world first, then the
/// regions of the big markets.
const REGIONS: [&str; 6] = ["wor", "us", "eu", "ss", "uk", "jp"];

/// Most genres kept for a game; the site lists a main genre and several sub-genres.
const MAX_GENRES: usize = 3;

/// The rating scale of ScreenScraper, 0 to 20.
const RATING_SCALE: f32 = 20.0;

/// The scale the launcher stores ratings in, 0 to 5.
const RATING_TARGET: f32 = 5.0;

/// Media type of the front of the box.
const MEDIA_COVER: &str = "box-2D";
/// Media type of a gameplay screenshot.
const MEDIA_SCREENSHOT: &str = "ss";
/// Media type of the logo ("wheel").
const MEDIA_LOGO: &str = "wheel";
/// Media type of the fan art, used as the hero image.
const MEDIA_HERO: &str = "fanart";

/// Words (lower case) of a failure body that name the developer credentials.
const DEVELOPER_WORDS: [&str; 3] = ["développeur", "developpeur", "devid"];
/// Words (lower case) of a failure body that name the quota.
const QUOTA_WORDS: [&str; 2] = ["quota", "dépassé"];
/// Words (lower case) of a failure body that say the game is not in the database.
const NOT_FOUND_WORDS: [&str; 2] = ["non trouv", "not found"];
/// Words (lower case) of a failure body that name the user's login.
const LOGIN_WORDS: [&str; 3] = ["login", "identifiant", "mot de passe"];
/// Words (lower case) of a failure body that say the service is closed.
const CLOSED_WORDS: [&str; 3] = ["fermé", "closed", "maintenance"];

/// Why an answer is not a game: the codes the core turns into a stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    /// The user's account (name or password) is refused.
    #[error("screenscraper_bad_credentials")]
    BadCredentials,
    /// The developer credentials of this build are refused or missing on the server's side.
    #[error("screenscraper_developer_refused")]
    DeveloperRefused,
    /// The requests allowed for the day (or the unknown games allowed) are used up.
    #[error("screenscraper_quota_exceeded")]
    QuotaExceeded,
    /// The service is closed, busy or in maintenance.
    #[error("screenscraper_closed")]
    Closed,
    /// The answer is neither JSON nor a failure we know.
    #[error("screenscraper_unreadable")]
    Unreadable,
}

/// What the answer says about the account's limits (`ssuser`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quota {
    /// Requests that may run at the same time.
    pub max_threads: u32,
    /// Requests made today.
    pub requests_today: u32,
    /// Requests allowed per day.
    pub max_requests_per_day: u32,
}

impl Quota {
    /// Whether today's requests are used up.
    pub fn reached(&self) -> bool {
        self.max_requests_per_day > 0 && self.requests_today >= self.max_requests_per_day
    }
}

/// What ScreenScraper knows of a game, texts already in the language asked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Game {
    /// Name.
    pub title: Option<String>,
    /// Synopsis.
    pub description: Option<String>,
    /// Release date as written (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`).
    pub release_date: Option<String>,
    /// Developer.
    pub developer: Option<String>,
    /// Publisher.
    pub publisher: Option<String>,
    /// Genres joined with a comma.
    pub genres: Option<String>,
    /// Most players.
    pub players: Option<u32>,
    /// Rating, 0 to 5.
    pub rating: Option<f32>,
    /// Address of the front of the box.
    pub cover: Option<String>,
    /// Address of the logo.
    pub logo: Option<String>,
    /// Address of the fan art.
    pub hero: Option<String>,
    /// Addresses of the screenshots, best region first.
    pub screenshots: Vec<String>,
}

/// A good answer: the game when the database has it, and the account's limits when it says them.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// The game, `None` when the database does not have it.
    pub game: Option<Game>,
    /// The limits of the account.
    pub quota: Option<Quota>,
}

/// Reads an answer. `language` is the two-letter code of the texts to prefer (`it`, `en`);
/// `fallback` is tried next.
pub fn parse_answer(
    status: u16,
    body: &str,
    language: &str,
    fallback: &str,
) -> Result<Answer, Failure> {
    let json = serde_json::from_str::<Value>(body).ok();
    let Some(response) = json.as_ref().and_then(|j| j.get("response")) else {
        return failure_of(status, body);
    };
    if !(200..300).contains(&status) {
        return failure_of(status, body);
    }
    Ok(Answer {
        game: response
            .get("jeu")
            .filter(|j| j.is_object())
            .map(|j| game_of(j, language, fallback)),
        quota: response.get("ssuser").and_then(quota_of),
    })
}

/// The result of a body that is not a game: "not found" is a good answer, the rest a failure.
fn failure_of(status: u16, body: &str) -> Result<Answer, Failure> {
    let text = body.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    let nothing = Ok(Answer {
        game: None,
        quota: None,
    });
    match status {
        404 => nothing,
        430 | 431 => Err(Failure::QuotaExceeded),
        403 => Err(Failure::DeveloperRefused),
        423 | 426 | 429 | 503 => Err(Failure::Closed),
        _ if has(&DEVELOPER_WORDS) => Err(Failure::DeveloperRefused),
        _ if has(&QUOTA_WORDS) => Err(Failure::QuotaExceeded),
        _ if has(&NOT_FOUND_WORDS) => nothing,
        _ if status == 401 || has(&LOGIN_WORDS) => Err(Failure::BadCredentials),
        _ if has(&CLOSED_WORDS) => Err(Failure::Closed),
        _ => Err(Failure::Unreadable),
    }
}

/// A JSON string or number as text.
fn text_of(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// A number written as a string or as a number.
fn number_of(value: Option<&Value>) -> Option<u32> {
    text_of(value?)?.parse().ok()
}

/// The limits in `ssuser`; `None` when none of its numbers is there.
fn quota_of(user: &Value) -> Option<Quota> {
    let max_threads = number_of(user.get("maxthreads"));
    let max_requests_per_day = number_of(user.get("maxrequestsperday"));
    if max_threads.is_none() && max_requests_per_day.is_none() {
        return None;
    }
    Some(Quota {
        max_threads: max_threads.unwrap_or(1),
        requests_today: number_of(user.get("requeststoday")).unwrap_or(0),
        max_requests_per_day: max_requests_per_day.unwrap_or(0),
    })
}

/// The text of a list of `{ <key>, text }` entries: the first of `prefs` that has one, else the
/// first entry with a text.
fn localized(list: Option<&Value>, key: &str, prefs: &[&str]) -> Option<String> {
    let entries = list?.as_array()?;
    let of = |entry: &Value| entry.get("text").and_then(text_of);
    for pref in prefs {
        let hit = entries
            .iter()
            .find(|e| e.get(key).and_then(Value::as_str) == Some(*pref));
        if let Some(text) = hit.and_then(of) {
            return Some(text);
        }
    }
    entries.iter().find_map(of)
}

/// The `text` of an object like `{ "id": "1", "text": "Nintendo" }`.
fn named(value: Option<&Value>) -> Option<String> {
    value?.get("text").and_then(text_of)
}

/// The most players of a text like `1`, `1-2` or `2-4`.
fn players_of(text: &str) -> Option<u32> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse::<u32>().ok())
        .max()
        .filter(|n| *n > 0)
}

/// The rating of a text out of 20 as 0 to 5; zero means "not rated".
fn rating_of(text: &str) -> Option<f32> {
    let value: f32 = text.trim().parse().ok()?;
    (value > 0.0 && value <= RATING_SCALE).then(|| value / RATING_SCALE * RATING_TARGET)
}

/// The genres in the language asked, without repeats.
fn genres_of(list: Option<&Value>, prefs: &[&str]) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for genre in list?.as_array()? {
        if let Some(name) = localized(genre.get("noms"), "langue", prefs) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out.truncate(MAX_GENRES);
    (!out.is_empty()).then(|| out.join(", "))
}

/// The addresses of one media type, the preferred region first.
fn media_urls(media: &[Value], kind: &str) -> Vec<String> {
    let mut found: Vec<(usize, String)> = media
        .iter()
        .filter(|m| m.get("type").and_then(Value::as_str) == Some(kind))
        .filter(|m| {
            m.get("parent")
                .and_then(Value::as_str)
                .is_none_or(|p| p == "jeu")
        })
        .filter_map(|m| {
            let url = m.get("url").and_then(text_of)?;
            let region = m.get("region").and_then(Value::as_str).unwrap_or_default();
            let rank = REGIONS.iter().position(|r| *r == region);
            Some((rank.unwrap_or(REGIONS.len()), url))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, url)| url).collect()
}

/// A game from its `jeu` object.
fn game_of(jeu: &Value, language: &str, fallback: &str) -> Game {
    let prefs = [language, fallback];
    let media = jeu
        .get("medias")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let first = |kind: &str| media_urls(media, kind).into_iter().next();
    let mut screenshots = media_urls(media, MEDIA_SCREENSHOT);
    screenshots.dedup();
    Game {
        title: localized(jeu.get("noms"), "region", &REGIONS)
            .or_else(|| jeu.get("nom").and_then(text_of)),
        description: localized(jeu.get("synopsis"), "langue", &prefs),
        release_date: localized(jeu.get("dates"), "region", &REGIONS),
        developer: named(jeu.get("developpeur")),
        publisher: named(jeu.get("editeur")),
        genres: genres_of(jeu.get("genres"), &prefs),
        players: named(jeu.get("joueurs")).and_then(|t| players_of(&t)),
        rating: named(jeu.get("note")).and_then(|t| rating_of(&t)),
        cover: first(MEDIA_COVER),
        logo: first(MEDIA_LOGO),
        hero: first(MEDIA_HERO),
        screenshots,
    }
}
