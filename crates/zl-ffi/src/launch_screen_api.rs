//! The launch screen half of the [`Core`] object: the display a game starts on in the
//! dual-screen mode, chosen for one game or for its console (RF-30, RF-62).

use zl_core as core;

use crate::appearance::LaunchScreen;
use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_record! {
    /// The launch screens chosen for a game and for its console.
    LaunchScreenChoice <=> core::LaunchScreenChoice {
        /// Chosen for the game.
        opt game: LaunchScreen,
        /// Chosen for its console.
        opt platform: LaunchScreen,
    }
}

#[uniffi::export]
impl Core {
    /// The launch screens chosen for a game and for its console.
    pub fn launch_screen_choice(&self, game_id: i64) -> Res<LaunchScreenChoice> {
        Ok(self.service().launch_screen_choice(game_id)?.into())
    }

    /// The screen a game starts on: the game's choice, else its console's; `None` leaves it to
    /// the `launch_screen` setting.
    pub fn launch_screen_for(&self, game_id: i64) -> Res<Option<LaunchScreen>> {
        let choice = self.service().launch_screen_choice(game_id)?;
        Ok(choice.effective().map(Into::into))
    }

    /// Sets or, with `None`, clears the launch screen of one game.
    pub fn set_game_launch_screen(&self, game_id: i64, screen: Option<LaunchScreen>) -> Res<()> {
        Ok(self
            .service()
            .set_game_launch_screen(game_id, screen.map(Into::into))?)
    }

    /// Sets or, with `None`, clears the launch screen of a console.
    pub fn set_platform_launch_screen(
        &self,
        platform_id: String,
        screen: Option<LaunchScreen>,
    ) -> Res<()> {
        Ok(self
            .service()
            .set_platform_launch_screen(&platform_id, screen.map(Into::into))?)
    }
}
