//! The Home widgets half of the [`Core`] object (RF-64): which widgets are on, and the random
//! picks of the Random game and Image widgets.

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;
use crate::types::GameEntry;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// A widget of the Home grid.
    HomeWidget <=> core::HomeWidget { Clock, LastPlayed, Recent, RandomGame, Today, Image }
}

#[uniffi::export]
impl Core {
    /// The widgets turned on, in order.
    pub fn home_widgets(&self) -> Res<Vec<HomeWidget>> {
        let on = self.service().home_widgets()?;
        Ok(on.into_iter().map(Into::into).collect())
    }

    /// Stores the widgets turned on, in order.
    pub fn set_home_widgets(&self, widgets: Vec<HomeWidget>) -> Res<()> {
        let list: Vec<core::HomeWidget> = widgets.into_iter().map(Into::into).collect();
        Ok(self.service().set_home_widgets(&list)?)
    }

    /// A game of the library for `seed`; the same seed gives the same game.
    pub fn random_game(&self, seed: u64) -> Res<Option<GameEntry>> {
        Ok(self.service().random_game(seed)?.map(Into::into))
    }

    /// A screenshot of the captures for `seed`.
    pub fn random_screenshot(&self, seed: u64) -> Res<Option<String>> {
        Ok(self.service().random_screenshot(seed)?)
    }
}
