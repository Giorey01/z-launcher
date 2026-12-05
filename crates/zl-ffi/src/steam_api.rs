//! The Steam half of the [`Core`] object: the account (Web API key and profile), its check,
//! the import of the owned games as `.steamappid` files and the friends for the social panel.

use std::sync::Arc;
use std::time::Duration;

use zl_config::steam::STEAM_STORE_DELAY_MS;
use zl_core as core;
use zl_net::UreqClient;

use crate::core_object::Core;
use crate::error::CoreError;
use crate::meta_api::{Bridge as ScrapeBridge, ImageScrapeReport, ScrapeListener};
use crate::scan::{Bridge, ScanListener};

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// Why Steam could not be used.
    SteamProblem <=> core::SteamProblem { NotSet, KeyRefused, PrivateProfile, UnknownProfile, Offline }
}
mirror_record! {
    /// What is configured (the key itself never goes back to the UI).
    SteamAccount <=> core::SteamAccount {
        /// Whether a key is stored.
        plain has_key: bool,
        /// The account as typed.
        opt account: String,
    }
}
mirror_record! {
    /// The result of an import.
    SteamImport <=> core::SteamImport {
        /// Games the account owns.
        plain owned: u32,
        /// Tag files written.
        plain added: u32,
        /// Owned games already in the library.
        plain present: u32,
        /// Why nothing was imported.
        opt problem: SteamProblem,
    }
}

mirror_enum! {
    /// Why games could not be read from a client's own Steam library.
    ClientImportProblem <=> core::ClientImportProblem { NoLibrary, Unreachable, NotFound }
}
mirror_record! {
    /// The result of an import from a client's own Steam library.
    ClientImport <=> core::ClientImport {
        /// Games fully installed in the client.
        plain installed: u32,
        /// Games still downloading in the client (not imported).
        plain downloading: u32,
        /// Game files written.
        plain added: u32,
        /// Installed games already in the library.
        plain present: u32,
        /// Why nothing could be read.
        opt problem: ClientImportProblem,
    }
}

mirror_enum! {
    /// What a Steam friend is doing.
    SteamPresence <=> zl_steam::Presence { Offline, Online, Busy, Away, Snooze, LookingToTrade, LookingToPlay }
}
mirror_record! {
    /// A Steam friend, as their public profile shows them.
    SteamFriend <=> zl_steam::Friend {
        /// SteamID64.
        plain steam_id: u64,
        /// Public name.
        plain name: String,
        /// URL of the largest avatar.
        opt avatar: String,
        /// What they are doing.
        plain presence: SteamPresence,
        /// The game they are playing.
        opt game: String,
        /// Its app id.
        opt game_appid: u32,
        /// Unix time they were last online.
        opt last_online: i64,
    }
}
mirror_record! {
    /// The friends of the stored account, or why they could not be read.
    SteamFriends <=> core::SteamFriends {
        /// Playing first, then online, then offline.
        list friends: SteamFriend,
        /// Why the list is empty, when it could not be read.
        opt problem: SteamProblem,
    }
}

#[uniffi::export]
impl Core {
    /// The Steam friends of the stored account (network calls). Blocks: call it off the main
    /// thread.
    pub fn steam_friends(&self) -> Res<SteamFriends> {
        Ok(self.service().steam_friends(&UreqClient::new())?.into())
    }

    /// The stored Steam account.
    pub fn steam_account(&self) -> Res<SteamAccount> {
        Ok(self.service().steam_account()?.into())
    }

    /// Stores the Web API key and the account; `None` keeps a value, blank removes it. A
    /// malformed value is `InvalidInput`.
    pub fn set_steam_account(&self, key: Option<String>, account: Option<String>) -> Res<()> {
        Ok(self
            .service()
            .set_steam_account(key.as_deref(), account.as_deref())?)
    }

    /// Checks the stored account against Steam (network call); `None` when it works.
    pub fn check_steam_account(&self) -> Res<Option<SteamProblem>> {
        let problem = self.service().check_steam_account(&UreqClient::new())?;
        Ok(problem.map(Into::into))
    }

    /// Fetches the store details (description, dates, genres, screenshots) of the Steam games of
    /// one game, of one platform or folder, or of the whole library when both are `None`. Only
    /// games without a description are asked. Blocks: call it off the main thread.
    pub fn fetch_steam_details(
        &self,
        platform: Option<String>,
        game_id: Option<i64>,
        listener: Arc<dyn ScrapeListener>,
    ) -> Res<ImageScrapeReport> {
        let target = match (game_id, platform) {
            (Some(id), _) => core::ScrapeTarget::Game(id),
            (None, Some(p)) => core::ScrapeTarget::Platform(p),
            (None, None) => core::ScrapeTarget::All,
        };
        let pause = Duration::from_millis(STEAM_STORE_DELAY_MS);
        let report = self.service().fetch_steam_details(
            &target,
            &UreqClient::new(),
            &ScrapeBridge(listener),
            pause,
        )?;
        Ok(report.into())
    }

    /// Imports the owned games and rescans. Blocks: call it off the main thread.
    pub fn import_steam_library(&self, listener: Arc<dyn ScanListener>) -> Res<SteamImport> {
        let report = self
            .service()
            .import_steam_library(&UreqClient::new(), &Bridge(listener))?;
        Ok(report.into())
    }

    /// Brings in the Steam games installed in `client`'s own library (DroidDeck), reading it on
    /// every one of `volumes` (roots of the internal storage and of the cards) through the save
    /// files access, then rescans. Blocks: call it off the main thread.
    pub fn import_client_games(
        &self,
        client: String,
        volumes: Vec<String>,
        listener: Arc<dyn ScanListener>,
    ) -> Res<ClientImport> {
        let report = self
            .service()
            .import_client_games(&client, &volumes, &Bridge(listener))?;
        Ok(report.into())
    }
}
