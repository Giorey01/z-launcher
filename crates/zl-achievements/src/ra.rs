//! The RetroAchievements Web API (RF-54): the game a hash belongs to, the achievements of a game
//! with the user's progress, the game list of a console (to match a game by hand), and a check
//! of the user's name and key.
//!
//! The user's name and API key go in the query of every call, as the service asks. Nothing here
//! sleeps or retries: the shared client already paces and retries, and the caller decides how
//! often to ask (the core caches every answer).

use serde_json::Value;
use thiserror::Error;
use zl_config::achievements::{RA_BASE_URL, RA_MEDIA_BASE_URL, RA_USER_AGENT};
use zl_net::{HttpClient, HttpError};

use crate::model::{Achievement, AchievementSet, Source};

/// Why a call to RetroAchievements failed; the app translates the code.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RaError {
    /// The service refused the name or the key (HTTP 401 or 403).
    #[error("key_refused")]
    KeyRefused,
    /// The service could not be reached or answered with an error status.
    #[error("network {0}")]
    Network(String),
    /// The answer was not the JSON expected.
    #[error("parse {0}")]
    Parse(String),
}

/// A game of the RetroAchievements list of a console.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RaGameHit {
    /// Game id.
    pub id: i64,
    /// Title.
    pub title: String,
    /// Achievements in its set.
    pub achievements: u32,
    /// Address of its icon.
    pub icon_url: String,
}

/// A client of the Web API with the user's account.
pub struct RaClient<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// The user's name on the site.
    user: String,
    /// The user's Web API key.
    key: String,
}

impl<'a> RaClient<'a> {
    /// A client that sends `user` and `key` with every call.
    pub fn new(http: &'a dyn HttpClient, user: &str, key: &str) -> Self {
        Self {
            http,
            user: user.trim().to_string(),
            key: key.trim().to_string(),
        }
    }

    /// Checks the name and the key against the site.
    pub fn check(&self) -> Result<(), RaError> {
        let url = format!(
            "{RA_BASE_URL}/API/API_GetUserProfile.php?z={}&y={}&u={}",
            enc(&self.user),
            enc(&self.key),
            enc(&self.user)
        );
        self.fetch(&url).map(|_| ())
    }

    /// The id of the game with this hash, `None` when the site does not know it. The lookup is
    /// the one every emulator makes and needs no key.
    pub fn game_id_for_hash(&self, hash: &str) -> Result<Option<i64>, RaError> {
        let url = format!("{RA_BASE_URL}/dorequest.php?r=gameid&m={}", enc(hash));
        let json = self.fetch(&url)?;
        let id = number(&json["GameID"]).filter(|id| *id > 0);
        Ok(id)
    }

    /// The achievements of a game and the user's progress on them.
    pub fn game_progress(&self, game_id: i64) -> Result<AchievementSet, RaError> {
        let url = format!(
            "{RA_BASE_URL}/API/API_GetGameInfoAndUserProgress.php?z={}&y={}&u={}&g={game_id}&a=1",
            enc(&self.user),
            enc(&self.key),
            enc(&self.user)
        );
        let json = self.fetch(&url)?;
        set_from_json(&json, game_id)
    }

    /// The games of a console that have achievements.
    pub fn game_list(&self, console: u32) -> Result<Vec<RaGameHit>, RaError> {
        let url = format!(
            "{RA_BASE_URL}/API/API_GetGameList.php?z={}&y={}&i={console}&f=1",
            enc(&self.user),
            enc(&self.key)
        );
        let json = self.fetch(&url)?;
        let list = json
            .as_array()
            .ok_or_else(|| RaError::Parse("game list".into()))?;
        Ok(list.iter().filter_map(hit_from_json).collect())
    }

    /// GETs `url` and reads the JSON of the answer.
    fn fetch(&self, url: &str) -> Result<Value, RaError> {
        let headers = [("User-Agent", RA_USER_AGENT)];
        let response = self.http.get(url, &headers).map_err(net_error)?;
        match response.status {
            401 | 403 => return Err(RaError::KeyRefused),
            s if !(200..300).contains(&s) => return Err(RaError::Network(format!("http {s}"))),
            _ => {}
        }
        serde_json::from_str(&response.body).map_err(|e| RaError::Parse(e.to_string()))
    }
}

/// Maps a transport error; a refused status is a refused key.
fn net_error(e: HttpError) -> RaError {
    match e {
        HttpError::Status(401 | 403) => RaError::KeyRefused,
        other => RaError::Network(other.to_string()),
    }
}

/// The games of `list` whose title contains every word of `query` (case and accents aside from
/// ASCII are not folded), the ones that start with the query first, at most `limit`.
pub fn search(list: &[RaGameHit], query: &str, limit: usize) -> Vec<RaGameHit> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(bool, &RaGameHit)> = list
        .iter()
        .filter_map(|game| {
            let title = game.title.to_lowercase();
            words
                .iter()
                .all(|w| title.contains(w.as_str()))
                .then(|| (title.starts_with(words[0].as_str()), game))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
    found
        .into_iter()
        .take(limit)
        .map(|(_, g)| g.clone())
        .collect()
}

/// A number the site writes as a JSON number or as text.
fn number(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse().ok()))
}

/// Text of a field, empty when it is missing.
fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// The address of an image the site names by a path (`/Images/...` or `Badge/...`).
fn media_url(path: &str) -> String {
    format!("{RA_MEDIA_BASE_URL}/{}", path.trim_start_matches('/'))
}

/// A game of the list, `None` when it has no id or no title.
fn hit_from_json(value: &Value) -> Option<RaGameHit> {
    let id = number(&value["ID"])?;
    let title = text(&value["Title"]);
    if title.is_empty() {
        return None;
    }
    Some(RaGameHit {
        id,
        title,
        achievements: number(&value["NumAchievements"])
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0),
        icon_url: media_url(&text(&value["ImageIcon"])),
    })
}

/// Seconds since the epoch of a `YYYY-MM-DD HH:MM:SS` UTC date, `None` when it is not one.
fn unix_of(date: &str) -> Option<i64> {
    let (day, time) = date.trim().split_once(' ')?;
    let mut d = day.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, dd) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':').map(|p| p.parse::<i64>().ok());
    let (h, mi, s) = (t.next()??, t.next()??, t.next()??);
    // Days from the civil date (the algorithm of H. Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + s)
}

/// One achievement of the `Achievements` object; `players` is the number of distinct players
/// of the game, to turn the count that won it into a share.
fn achievement_from_json(value: &Value, players: Option<i64>) -> Option<Achievement> {
    let id = number(&value["ID"])?;
    let earned = value["DateEarned"].as_str();
    let earned_hardcore = value["DateEarnedHardcore"].as_str();
    let badge = text(&value["BadgeName"]);
    let rarity = number(&value["NumAwarded"])
        .zip(players.filter(|p| *p > 0))
        .map(|(won, all)| (won as f32 / all as f32 * 100.0).min(100.0));
    Some(Achievement {
        id: id.to_string(),
        title: text(&value["Title"]),
        description: text(&value["Description"]),
        points: number(&value["Points"])
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0),
        icon_url: media_url(&format!("Badge/{badge}.png")),
        icon_locked_url: media_url(&format!("Badge/{badge}_lock.png")),
        unlocked: earned.is_some() || earned_hardcore.is_some(),
        hardcore: earned_hardcore.is_some(),
        unlocked_at: earned_hardcore.or(earned).and_then(unix_of),
        rarity,
    })
}

/// The set of a `GetGameInfoAndUserProgress` answer. The `Achievements` field is an object
/// keyed by id, or an empty array when the game has none.
fn set_from_json(json: &Value, game_id: i64) -> Result<AchievementSet, RaError> {
    let title = text(&json["Title"]);
    if title.is_empty() {
        return Err(RaError::Parse("no title".into()));
    }
    let players =
        number(&json["NumDistinctPlayers"]).or_else(|| number(&json["NumDistinctPlayersCasual"]));
    let mut achievements: Vec<(i64, Achievement)> = match json["Achievements"].as_object() {
        Some(map) => map
            .values()
            .filter_map(|v| {
                achievement_from_json(v, players)
                    .map(|a| (number(&v["DisplayOrder"]).unwrap_or(0), a))
            })
            .collect(),
        None => Vec::new(),
    };
    achievements.sort_by_key(|(order, a)| (*order, a.id.parse::<i64>().unwrap_or(0)));
    Ok(AchievementSet {
        source: Source::Ra,
        game_id: number(&json["ID"]).unwrap_or(game_id),
        title,
        achievements: achievements.into_iter().map(|(_, a)| a).collect(),
    })
}

/// Percent-encodes `text` for a query value.
fn enc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}
