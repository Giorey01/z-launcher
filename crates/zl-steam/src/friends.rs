//! The user's Steam friends, read only, with the Web API and their own key (RF-69).
//!
//! `ISteamUser/GetFriendList` answers `{"friendslist": {"friends": [{"steamid": "...",
//! "relationship": "friend", "friend_since": n}]}}`, and HTTP 401 when the profile keeps its
//! friends private. `ISteamUser/GetPlayerSummaries/v2` takes up to 100 comma-separated ids and
//! answers `{"response": {"players": [...]}}` with the public name, the avatar, the state and,
//! while one plays, the game's name and app id.

use serde::Deserialize;
use zl_config::steam::STEAM_WEB_API_BASE;

use crate::error::SteamError;
use crate::web::SteamWeb;

/// Most ids one `GetPlayerSummaries` call takes. A format fact.
pub const SUMMARIES_PER_CALL: usize = 100;

/// What a friend is doing, as Steam's `personastate` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Presence {
    /// Offline (0), or a state the profile hides.
    Offline,
    /// Online (1).
    Online,
    /// Busy (2).
    Busy,
    /// Away (3).
    Away,
    /// Snooze (4): away for long.
    Snooze,
    /// Looking to trade (5).
    LookingToTrade,
    /// Looking to play (6).
    LookingToPlay,
}

impl Presence {
    /// The state for Steam's number; an unknown one is offline.
    pub fn from_code(code: u8) -> Presence {
        match code {
            1 => Presence::Online,
            2 => Presence::Busy,
            3 => Presence::Away,
            4 => Presence::Snooze,
            5 => Presence::LookingToTrade,
            6 => Presence::LookingToPlay,
            _ => Presence::Offline,
        }
    }
}

/// One friend, as their public profile shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    /// SteamID64.
    pub steam_id: u64,
    /// Public name.
    pub name: String,
    /// URL of the largest avatar, if any.
    pub avatar: Option<String>,
    /// What they are doing.
    pub presence: Presence,
    /// Name of the game they are playing, if any.
    pub game: Option<String>,
    /// App id of that game, if Steam knows it.
    pub game_appid: Option<u32>,
    /// Unix time they were last online, if the profile shows it.
    pub last_online: Option<i64>,
}

/// The `friendslist` of `GetFriendList`.
#[derive(Debug, Deserialize)]
struct FriendList {
    /// The list.
    friendslist: Friends,
}

/// The friends of the list.
#[derive(Debug, Deserialize)]
struct Friends {
    /// One row per friend.
    #[serde(default)]
    friends: Vec<FriendRow>,
}

/// One row of the list.
#[derive(Debug, Deserialize)]
struct FriendRow {
    /// SteamID64 as text.
    steamid: String,
}

/// The `response` of `GetPlayerSummaries`.
#[derive(Debug, Deserialize)]
struct Summaries {
    /// The envelope.
    response: Players,
}

/// The players of the answer.
#[derive(Debug, Deserialize)]
struct Players {
    /// One per id found.
    #[serde(default)]
    players: Vec<Summary>,
}

/// One public profile.
#[derive(Debug, Deserialize)]
struct Summary {
    /// SteamID64 as text.
    steamid: String,
    /// Public name.
    #[serde(default)]
    personaname: String,
    /// Largest avatar.
    avatarfull: Option<String>,
    /// State number.
    #[serde(default)]
    personastate: u8,
    /// Name of the game being played.
    gameextrainfo: Option<String>,
    /// App id of the game being played, as text.
    gameid: Option<String>,
    /// Last time online.
    lastlogoff: Option<i64>,
}

/// The friend of a profile; `None` when its id is not a number.
fn friend_of(s: Summary) -> Option<Friend> {
    Some(Friend {
        steam_id: s.steamid.parse().ok()?,
        name: s.personaname,
        avatar: s.avatarfull.filter(|a| !a.is_empty()),
        presence: Presence::from_code(s.personastate),
        game: s.gameextrainfo.filter(|g| !g.trim().is_empty()),
        game_appid: s.gameid.and_then(|g| g.parse().ok()),
        last_online: s.lastlogoff,
    })
}

impl SteamWeb<'_> {
    /// The SteamID64s of `steam_id`'s friends. A private list is [`SteamError::PrivateProfile`].
    pub fn friend_ids(&self, steam_id: u64) -> Result<Vec<u64>, SteamError> {
        let url = format!(
            "{STEAM_WEB_API_BASE}/ISteamUser/GetFriendList/v1/?key={}&steamid={steam_id}\
             &relationship=friend",
            self.key()
        );
        let list: FriendList = self.get_json(&url, SteamError::PrivateProfile)?;
        Ok(list
            .friendslist
            .friends
            .iter()
            .filter_map(|f| f.steamid.parse().ok())
            .collect())
    }

    /// The public profiles of `ids`, [`SUMMARIES_PER_CALL`] at a time, in Steam's order.
    pub fn summaries(&self, ids: &[u64]) -> Result<Vec<Friend>, SteamError> {
        let mut out = Vec::with_capacity(ids.len());
        for chunk in ids.chunks(SUMMARIES_PER_CALL) {
            let list: Vec<String> = chunk.iter().map(u64::to_string).collect();
            let url = format!(
                "{STEAM_WEB_API_BASE}/ISteamUser/GetPlayerSummaries/v2/?key={}&steamids={}",
                self.key(),
                list.join(",")
            );
            let page: Summaries = self.get_json(&url, SteamError::KeyRefused)?;
            out.extend(page.response.players.into_iter().filter_map(friend_of));
        }
        Ok(out)
    }

    /// `steam_id`'s friends with their profiles.
    pub fn friends(&self, steam_id: u64) -> Result<Vec<Friend>, SteamError> {
        let ids = self.friend_ids(steam_id)?;
        self.summaries(&ids)
    }
}
