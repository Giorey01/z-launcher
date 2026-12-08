//! Native versions of a game (recompilations and ports that are Android apps) shown inside the
//! game they come from. An app filed under a console (`crate::app_games`) and a game of the same
//! console are the same game when they share the Switch title id (in a file name, as
//! `[0100…]`) or, without one, the title once the tags of the file name are gone. The app then
//! leaves the grid and becomes another way to start the game: the first launch asks which one,
//! and the answer is kept per game.

use zl_library::switch_base_title_id;
use zl_media::display_title;

use crate::error::CoreError;
use crate::types::{GameEntry, NativePort};
use crate::Service;

/// Setting key of how a game starts (`emulator`, or the package of one of its native versions).
fn runner_key(game_id: i64) -> String {
    format!("game.runner.{game_id}")
}

/// The stored value that means "with the emulator".
pub(crate) const RUNNER_EMULATOR: &str = "emulator";

/// What two entries of a console are compared by: the Switch title id when a name has one, and
/// the title in lower case with only letters and digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MatchKey {
    /// Base title id of a Switch game.
    pub title_id: Option<String>,
    /// Title without tags, lower case, words of letters and digits.
    pub title: String,
}

impl MatchKey {
    /// The key of a game called `names` (its title and file names), the first is the title.
    pub(crate) fn of(platform: &str, names: &[&str]) -> MatchKey {
        let title_id = (platform == "switch")
            .then(|| names.iter().find_map(|n| switch_base_title_id(n)))
            .flatten();
        let title = names
            .first()
            .map(|t| plain(&display_title(t)))
            .unwrap_or_default();
        MatchKey { title_id, title }
    }

    /// Whether two keys name the same game: equal title ids when both have one, else equal titles.
    pub(crate) fn same(&self, other: &MatchKey) -> bool {
        match (&self.title_id, &other.title_id) {
            (Some(a), Some(b)) => a == b,
            _ => !self.title.is_empty() && self.title == other.title,
        }
    }
}

/// `text` in lower case with runs of other characters turned into single spaces.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Moves each app of `entries` that matches a game of its console into that game's `ports`
/// (the first matching game, by position) and drops it from the list. `keys` holds the key of
/// each entry, in the same order.
pub(crate) fn fold_ports(entries: Vec<GameEntry>, keys: &[MatchKey]) -> Vec<GameEntry> {
    let mut home: Vec<Option<usize>> = vec![None; entries.len()];
    for (i, app) in entries.iter().enumerate() {
        if app.app_package.is_none() {
            continue;
        }
        home[i] = entries.iter().enumerate().position(|(j, game)| {
            game.app_package.is_none()
                && game.platform_id == app.platform_id
                && keys[j].same(&keys[i])
        });
    }
    let mut out: Vec<Option<GameEntry>> = entries.into_iter().map(Some).collect();
    for (i, target) in home.iter().enumerate() {
        let Some(j) = *target else {
            continue;
        };
        let Some(app) = out[i].take() else {
            continue;
        };
        if let (Some(game), Some(package)) = (out[j].as_mut(), app.app_package) {
            game.ports.push(NativePort {
                game_id: app.id,
                package,
                title: app.display_title,
            });
        }
    }
    out.into_iter().flatten().collect()
}

impl Service {
    /// How `game_id` starts when it has native versions: `Some("emulator")`, the package of one
    /// of them, or `None` when the user has not chosen yet.
    pub fn game_runner(&self, game_id: i64) -> Result<Option<String>, CoreError> {
        Ok(self
            .db()
            .setting(&runner_key(game_id))?
            .filter(|v| !v.is_empty()))
    }

    /// Keeps how `game_id` starts: [`RUNNER_EMULATOR`], the package of a native version, or
    /// `None` to ask again at the next launch.
    pub fn set_game_runner(&self, game_id: i64, runner: Option<&str>) -> Result<(), CoreError> {
        let db = self.db();
        db.game(game_id)?.ok_or(CoreError::NotFound)?;
        db.set_setting(&runner_key(game_id), runner.unwrap_or(""))?;
        Ok(())
    }

    /// The native versions of `game_id` (empty for a game without, or one that is itself an app).
    pub fn native_ports(&self, game_id: i64) -> Result<Vec<NativePort>, CoreError> {
        let platform = {
            let db = self.db();
            let game = db.game(game_id)?.ok_or(CoreError::NotFound)?;
            self.canonical_id(&game.platform_id)
        };
        Ok(self
            .listed_games(Some(&platform))?
            .into_iter()
            .find(|g| g.id == game_id)
            .map(|g| g.ports)
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zl_db::GameKind;

    /// A game entry for the tests.
    fn entry(id: i64, title: &str, package: Option<&str>) -> GameEntry {
        GameEntry {
            id,
            title: title.to_string(),
            platform_id: "switch".to_string(),
            platform_name: "Nintendo Switch".to_string(),
            kind: GameKind::Rom,
            missing: false,
            display_title: display_title(title),
            icon: None,
            hero: None,
            logo: None,
            app_package: package.map(str::to_string),
            favorite: false,
            ports: Vec::new(),
        }
    }

    /// Title ids decide when both sides have one; otherwise the titles without tags.
    #[test]
    fn keys_match_by_title_id_then_title() {
        let rom = MatchKey::of(
            "switch",
            &["Kirby and the Forgotten Land [01004D300C5AE000][v0]"],
        );
        let app = MatchKey::of("switch", &["Kirby: The Forgotten Land [01004D300C5AE800]"]);
        assert!(rom.same(&app), "an update id names its base game");
        let plain_app = MatchKey::of("switch", &["Kirby and the Forgotten Land"]);
        assert!(rom.same(&plain_app));
        let other = MatchKey::of("switch", &["Pikmin 4 [0100B7C00933A000]"]);
        assert!(!rom.same(&other));
        let n64 = MatchKey::of("n64", &["Zelda 64 [0100B7C00933A000]"]);
        assert_eq!(n64.title_id, None, "title ids are read for Switch only");
    }

    /// The app moves into its game and leaves the list; an app without a game stays.
    #[test]
    fn apps_fold_into_their_game() {
        let entries = vec![
            entry(
                1,
                "Kirby and the Forgotten Land [01004D300C5AE000][v0]",
                None,
            ),
            entry(
                2,
                "Kirby and the Forgotten Land",
                Some("org.example.native"),
            ),
            entry(3, "Some Recomp", Some("org.example.other")),
        ];
        let keys: Vec<MatchKey> = entries
            .iter()
            .map(|e| MatchKey::of("switch", &[e.title.as_str()]))
            .collect();
        let folded = fold_ports(entries, &keys);
        let ids: Vec<i64> = folded.iter().map(|g| g.id).collect();
        assert_eq!(ids, [1, 3]);
        assert_eq!(
            folded[0].ports,
            [NativePort {
                game_id: 2,
                package: "org.example.native".to_string(),
                title: "Kirby and the Forgotten Land".to_string(),
            }]
        );
        assert!(folded[1].ports.is_empty());
    }
}
