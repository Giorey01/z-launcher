//! Steam achievements of an app (RF-56) from the Web API with the user's own key: the schema of
//! the game (`ISteamUserStats/GetSchemaForGame`: titles, descriptions, icons) and the user's
//! progress (`GetPlayerAchievements`), merged into one [`AchievementSet`].

use serde_json::Value;
use thiserror::Error;
use zl_config::achievements::STEAM_API_BASE_URL;
use zl_net::{HttpClient, HttpError};

use crate::model::{Achievement, AchievementSet, Source};

/// Why the achievements of a Steam app could not be read; the app translates the code.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SteamAchError {
    /// Steam refused the key (HTTP 401).
    #[error("key_refused")]
    KeyRefused,
    /// The profile hides its game details (HTTP 403 or `success: false`).
    #[error("private_profile")]
    PrivateProfile,
    /// The app has no achievements.
    #[error("no_achievements")]
    NoAchievements,
    /// Steam could not be reached, or answered with an error status.
    #[error("network {0}")]
    Network(String),
    /// The answer was not the JSON expected.
    #[error("parse {0}")]
    Parse(String),
}

/// A client of the Steam Web API with the user's key.
pub struct SteamAchievements<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
    /// The user's key.
    key: String,
}

impl<'a> SteamAchievements<'a> {
    /// A client that sends `key` with every call.
    pub fn new(http: &'a dyn HttpClient, key: &str) -> Self {
        Self {
            http,
            key: key.trim().to_string(),
        }
    }

    /// The achievements of `app_id` with the progress of `steam_id`, texts in `language` (a Steam
    /// language name such as `english` or `italian`).
    pub fn achievements(
        &self,
        steam_id: u64,
        app_id: u32,
        language: &str,
    ) -> Result<AchievementSet, SteamAchError> {
        let schema = self.schema(app_id, language)?;
        let url = format!(
            "{STEAM_API_BASE_URL}/ISteamUserStats/GetPlayerAchievements/v1/?key={}&steamid={steam_id}\
             &appid={app_id}&l={language}",
            self.key
        );
        let json = self.fetch(&url)?;
        let stats = &json["playerstats"];
        if stats["success"] == Value::Bool(false) {
            return Err(SteamAchError::PrivateProfile);
        }
        Ok(merge(app_id, &schema, stats["achievements"].as_array()))
    }

    /// The `game` object of the schema: its name and its achievements.
    fn schema(&self, app_id: u32, language: &str) -> Result<Value, SteamAchError> {
        let url = format!(
            "{STEAM_API_BASE_URL}/ISteamUserStats/GetSchemaForGame/v2/?key={}&appid={app_id}&l={language}",
            self.key
        );
        let json = self.fetch(&url)?;
        let game = json["game"].clone();
        match game["availableGameStats"]["achievements"].as_array() {
            Some(list) if !list.is_empty() => Ok(game),
            _ => Err(SteamAchError::NoAchievements),
        }
    }

    /// GETs `url` and reads the JSON of the answer.
    fn fetch(&self, url: &str) -> Result<Value, SteamAchError> {
        let response = self.http.get(url, &[]).map_err(net_error)?;
        match response.status {
            401 => return Err(SteamAchError::KeyRefused),
            403 => return Err(SteamAchError::PrivateProfile),
            400 => return Err(SteamAchError::NoAchievements),
            s if !(200..300).contains(&s) => {
                return Err(SteamAchError::Network(format!("http {s}")))
            }
            _ => {}
        }
        serde_json::from_str(&response.body).map_err(|e| SteamAchError::Parse(e.to_string()))
    }
}

/// Maps a transport error; a refused status is a refused key or a private profile.
fn net_error(e: HttpError) -> SteamAchError {
    match e {
        HttpError::Status(401) => SteamAchError::KeyRefused,
        HttpError::Status(403) => SteamAchError::PrivateProfile,
        HttpError::Status(400) => SteamAchError::NoAchievements,
        other => SteamAchError::Network(other.to_string()),
    }
}

/// Text of a field, empty when it is missing.
fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// The schema's achievements with what the user has done on each.
fn merge(app_id: u32, schema: &Value, played: Option<&Vec<Value>>) -> AchievementSet {
    let empty = Vec::new();
    let played = played.unwrap_or(&empty);
    let list = schema["availableGameStats"]["achievements"]
        .as_array()
        .unwrap_or(&empty);
    let achievements = list
        .iter()
        .map(|entry| {
            let name = text(&entry["name"]);
            let mine = played.iter().find(|p| p["apiname"].as_str() == Some(&name));
            let unlocked = mine.is_some_and(|p| p["achieved"].as_i64() == Some(1));
            Achievement {
                title: text(&entry["displayName"]),
                description: text(&entry["description"]),
                points: 0,
                icon_url: text(&entry["icon"]),
                icon_locked_url: text(&entry["icongray"]),
                unlocked,
                hardcore: false,
                unlocked_at: mine
                    .and_then(|p| p["unlocktime"].as_i64())
                    .filter(|t| unlocked && *t > 0),
                rarity: None,
                id: name,
            }
        })
        .collect();
    AchievementSet {
        source: Source::Steam,
        game_id: i64::from(app_id),
        title: text(&schema["gameName"]),
        achievements,
    }
}
