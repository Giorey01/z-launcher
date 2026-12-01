//! The user's Steam friends for the social panel (RF-69): read only, with their own Web API key,
//! in the order a player wants them: who is playing first, then who is online, then the others.

use std::cmp::Ordering;

use zl_net::HttpClient;
use zl_steam::{Friend, Presence, SteamWeb};

use crate::error::CoreError;
use crate::steam_library::{problem_of, SteamProblem};
use crate::Service;

/// The friends, or why they could not be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SteamFriends {
    /// The friends, sorted (see the module docs).
    pub friends: Vec<Friend>,
    /// Why the list is empty, when it could not be read.
    pub problem: Option<SteamProblem>,
}

/// The rank of a friend in the list: playing, online in any way, offline.
fn rank(friend: &Friend) -> u8 {
    match (friend.game.is_some(), friend.presence) {
        (true, _) => 0,
        (false, Presence::Offline) => 2,
        (false, _) => 1,
    }
}

/// Playing first, then online, then offline; by name within each, ignoring case.
fn friend_order(a: &Friend, b: &Friend) -> Ordering {
    rank(a)
        .cmp(&rank(b))
        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
}

impl Service {
    /// The stored account's Steam friends (network calls; call it off the main thread).
    pub fn steam_friends(&self, http: &dyn HttpClient) -> Result<SteamFriends, CoreError> {
        let Some(key) = self.steam_key()? else {
            return Ok(SteamFriends {
                friends: Vec::new(),
                problem: Some(SteamProblem::NotSet),
            });
        };
        let web = SteamWeb::new(http, &key);
        let read = self
            .steam_credentials(&web)
            .and_then(|id| web.friends(id).map_err(|e| problem_of(&e)));
        Ok(match read {
            Ok(mut friends) => {
                friends.sort_by(friend_order);
                SteamFriends {
                    friends,
                    problem: None,
                }
            }
            Err(problem) => SteamFriends {
                friends: Vec::new(),
                problem: Some(problem),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A friend named `name` in `presence`, playing `game`.
    fn friend(name: &str, presence: Presence, game: Option<&str>) -> Friend {
        Friend {
            steam_id: 1,
            name: name.to_string(),
            avatar: None,
            presence,
            game: game.map(str::to_string),
            game_appid: None,
            last_online: None,
        }
    }

    /// Playing beats online, online beats offline, and names sort without regard to case.
    #[test]
    fn players_then_online_then_offline() {
        let mut list = [
            friend("zed", Presence::Offline, None),
            friend("Bob", Presence::Away, None),
            friend("amy", Presence::Online, None),
            friend("Max", Presence::Online, Some("Hades")),
            friend("Al", Presence::Offline, None),
        ];
        list.sort_by(friend_order);
        let names: Vec<&str> = list.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Max", "amy", "Bob", "Al", "zed"]);
    }
}
