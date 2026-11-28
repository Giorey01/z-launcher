//! What RetroAchievements and Steam give, in one shape: a set of achievements with the user's
//! progress. The set is also what the database caches (as JSON), so unlocks can be compared
//! between two readings.

use serde::{Deserialize, Serialize};

/// Where a set comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// RetroAchievements.
    Ra,
    /// Steam.
    Steam,
}

impl Source {
    /// Stable spelling stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Ra => "ra",
            Source::Steam => "steam",
        }
    }

    /// Reads the stored spelling back.
    pub fn parse(text: &str) -> Option<Source> {
        match text {
            "ra" => Some(Source::Ra),
            "steam" => Some(Source::Steam),
            _ => None,
        }
    }
}

/// One achievement and whether the user has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Achievement {
    /// Id in the service (a number for RetroAchievements, the API name for Steam).
    pub id: String,
    /// Title.
    pub title: String,
    /// What to do to win it (empty for a Steam achievement that is hidden and still locked).
    pub description: String,
    /// Points it gives (0 on Steam, which has none).
    pub points: u32,
    /// Address of the icon in colour.
    pub icon_url: String,
    /// Address of the icon of a locked one (grey).
    pub icon_locked_url: String,
    /// The user has it.
    pub unlocked: bool,
    /// The user won it in hardcore mode (RetroAchievements only).
    pub hardcore: bool,
    /// When the user won it, Unix seconds.
    pub unlocked_at: Option<i64>,
    /// Share of the players that have it, 0 to 100, when the service says.
    pub rarity: Option<f32>,
}

/// The achievements of a game with the progress of the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AchievementSet {
    /// The service.
    pub source: Source,
    /// Id of the game in the service (RetroAchievements game id, Steam app id).
    pub game_id: i64,
    /// Title of the game in the service.
    pub title: String,
    /// The achievements, in the order of the service (RetroAchievements: its display order).
    pub achievements: Vec<Achievement>,
}

impl AchievementSet {
    /// Achievements in the set.
    pub fn total(&self) -> u32 {
        u32::try_from(self.achievements.len()).unwrap_or(u32::MAX)
    }

    /// Achievements the user has.
    pub fn unlocked(&self) -> u32 {
        count(self.achievements.iter().filter(|a| a.unlocked))
    }

    /// Achievements the user won in hardcore mode.
    pub fn hardcore(&self) -> u32 {
        count(self.achievements.iter().filter(|a| a.hardcore))
    }

    /// Points of the whole set.
    pub fn points(&self) -> u32 {
        self.achievements.iter().map(|a| a.points).sum()
    }

    /// Points of the achievements the user has.
    pub fn points_earned(&self) -> u32 {
        self.achievements
            .iter()
            .filter(|a| a.unlocked)
            .map(|a| a.points)
            .sum()
    }

    /// The achievements `self` has unlocked that `earlier` had not (matched by id).
    pub fn newly_unlocked(&self, earlier: &AchievementSet) -> Vec<&Achievement> {
        self.achievements
            .iter()
            .filter(|a| a.unlocked)
            .filter(|a| {
                !earlier
                    .achievements
                    .iter()
                    .any(|old| old.id == a.id && old.unlocked)
            })
            .collect()
    }
}

/// Number of items of an iterator as a `u32`.
fn count<'a>(items: impl Iterator<Item = &'a Achievement>) -> u32 {
    u32::try_from(items.count()).unwrap_or(u32::MAX)
}
