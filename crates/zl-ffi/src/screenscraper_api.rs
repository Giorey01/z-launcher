//! ScreenScraper in the [`Core`] object: the build's developer credentials and the language the
//! app gives the core at start, and the user's account (kept in the secret store, never given
//! back; only the name is).

use zl_core as core;
use zl_net::UreqClient;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// The answer of ScreenScraper to an account.
    AccountCheck <=> core::AccountCheck { Valid, Refused, Unavailable, Offline }
}
mirror_record! {
    /// What the settings page shows about ScreenScraper.
    ScreenScraperState <=> core::ScreenScraperState {
        /// Whether this build has developer credentials, so the source can be used at all.
        plain available: bool,
        /// The account's name when one is stored.
        opt user: String,
    }
}

#[uniffi::export]
impl Core {
    /// Gives the core the developer credentials of this build; a blank part means a build
    /// without them. Returns whether ScreenScraper can be used. Kept in memory only.
    pub fn set_screenscraper_developer(
        &self,
        id: String,
        password: String,
        software: String,
    ) -> bool {
        self.service()
            .set_screenscraper_developer(&id, &password, &software)
    }

    /// Tells the core the language (two letters) of the texts to prefer from online sources.
    pub fn set_metadata_language(&self, language: String) {
        self.service().set_metadata_language(&language);
    }

    /// Whether this build can use ScreenScraper, and the stored account's name.
    pub fn screenscraper_state(&self) -> ScreenScraperState {
        self.service().screenscraper_state().into()
    }

    /// Stores the account; both `None` removes it, and a name without a password keeps the stored
    /// password. A blank or too long value is `InvalidInput`.
    pub fn set_screenscraper_account(
        &self,
        user: Option<String>,
        password: Option<String>,
    ) -> Res<()> {
        Ok(self
            .service()
            .set_screenscraper_account(user.as_deref(), password.as_deref())?)
    }

    /// Asks ScreenScraper whether it accepts the account (network call; nothing stored). Without
    /// a password the stored one is used.
    pub fn check_screenscraper_account(
        &self,
        user: String,
        password: Option<String>,
    ) -> AccountCheck {
        self.service()
            .check_screenscraper_account(&user, password.as_deref(), &UreqClient::new())
            .into()
    }
}
