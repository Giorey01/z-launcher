//! The display a game starts on in the dual-screen mode (RF-30, RF-62), chosen for one game or
//! for its console. The game's choice wins over the console's; with neither the global
//! `launch_screen` setting decides, which the app reads from the settings it already has.

use crate::appearance_types::LaunchScreen;
use crate::error::CoreError;
use crate::Service;

/// The choices that apply to one game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaunchScreenChoice {
    /// Chosen for this game.
    pub game: Option<LaunchScreen>,
    /// Chosen for its console.
    pub platform: Option<LaunchScreen>,
}

impl LaunchScreenChoice {
    /// The screen that applies: the game's, else the console's; `None` leaves it to the setting.
    pub fn effective(self) -> Option<LaunchScreen> {
        self.game.or(self.platform)
    }
}

/// Reads a stored screen back; an unknown text counts as no choice.
fn parse(stored: Option<String>) -> Option<LaunchScreen> {
    stored.as_deref().and_then(LaunchScreen::parse_text)
}

impl Service {
    /// The choices of the game and of its console.
    pub fn launch_screen_choice(&self, game_id: i64) -> Result<LaunchScreenChoice, CoreError> {
        let db = self.db();
        let game = db.game(game_id)?.ok_or(CoreError::NotFound)?;
        let platform = self.canonical_id(&game.platform_id);
        Ok(LaunchScreenChoice {
            game: parse(db.game_launch_screen(game_id)?),
            platform: parse(db.platform_launch_screen(&platform)?),
        })
    }

    /// Sets or, with `None`, clears the screen of one game.
    pub fn set_game_launch_screen(
        &self,
        game_id: i64,
        screen: Option<LaunchScreen>,
    ) -> Result<(), CoreError> {
        let db = self.db();
        db.game(game_id)?.ok_or(CoreError::NotFound)?;
        db.set_game_launch_screen(game_id, screen.map(LaunchScreen::as_str))?;
        Ok(())
    }

    /// Sets or, with `None`, clears the screen of a console (by any of its ids).
    pub fn set_platform_launch_screen(
        &self,
        platform_id: &str,
        screen: Option<LaunchScreen>,
    ) -> Result<(), CoreError> {
        let id = self.canonical_id(platform_id);
        self.db()
            .set_platform_launch_screen(&id, screen.map(LaunchScreen::as_str))?;
        Ok(())
    }
}
