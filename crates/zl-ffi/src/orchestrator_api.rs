//! The metadata orchestrator half of the [`Core`] object: the user's choices (source order and
//! switches, mode, fields, unmetered-only) and the one call that runs the sources.

use std::sync::Arc;

use zl_core as core;
use zl_db::ScraperSource;
use zl_net::UreqClient;

use crate::core_object::Core;
use crate::error::CoreError;
use crate::meta_api::{Bridge, ScrapeListener};
use crate::types::GameEntry;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

/// A metadata source the user can order and switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MetaSource {
    /// SteamGridDB: cover, hero, logo (needs the user's key).
    SteamGridDb,
    /// The public Steam store page of games with a Steam id.
    SteamStore,
    /// The user's ES-DE gamelists.
    Esde,
    /// libretro-database, matched by the games' checksums.
    LibretroDb,
    /// HowLongToBeat: the times to beat each game.
    Hltb,
    /// ScreenScraper: texts and art by checksum and file name (needs the user's account).
    ScreenScraper,
    /// Nintendo Switch games: titledb and Nintendo of Europe's store, without an account.
    Switch,
    /// GameTDB: texts of Wii, GameCube, Wii U, DS, 3DS and PlayStation 3 games by disc id.
    GameTdb,
    /// libretro-thumbnails: box art and snapshots named after the catalogue.
    Thumbnails,
}

impl MetaSource {
    /// The source in the core's spelling.
    pub(crate) fn to_core(self) -> ScraperSource {
        match self {
            MetaSource::SteamGridDb => ScraperSource::SteamGridDb,
            MetaSource::SteamStore => ScraperSource::SteamStore,
            MetaSource::Esde => ScraperSource::Esde,
            MetaSource::LibretroDb => ScraperSource::LibretroDb,
            MetaSource::Hltb => ScraperSource::Hltb,
            MetaSource::ScreenScraper => ScraperSource::ScreenScraper,
            MetaSource::Switch => ScraperSource::Switch,
            MetaSource::GameTdb => ScraperSource::GameTdb,
            MetaSource::Thumbnails => ScraperSource::Thumbnails,
        }
    }

    /// The source the user can order, `None` for the core's internal `User` marker.
    pub(crate) fn from_core(source: ScraperSource) -> Option<MetaSource> {
        match source {
            ScraperSource::SteamGridDb => Some(MetaSource::SteamGridDb),
            ScraperSource::SteamStore => Some(MetaSource::SteamStore),
            ScraperSource::Esde => Some(MetaSource::Esde),
            ScraperSource::LibretroDb => Some(MetaSource::LibretroDb),
            ScraperSource::Hltb => Some(MetaSource::Hltb),
            ScraperSource::ScreenScraper => Some(MetaSource::ScreenScraper),
            ScraperSource::Switch => Some(MetaSource::Switch),
            ScraperSource::GameTdb => Some(MetaSource::GameTdb),
            ScraperSource::Thumbnails => Some(MetaSource::Thumbnails),
            ScraperSource::User => None,
        }
    }
}

mirror_enum! {
    /// Which fields a run of the user's writes.
    MetaMode <=> zl_db::ScrapeMode { MissingOnly, ChosenFields, ForceAll }
}
mirror_enum! {
    /// A field of a game that sources fill.
    FillField <=> zl_meta::Field {
        Title, Description, ReleaseDate, Developer, Publisher, Genres, Players, Rating, Cover, Hero,
        Logo
    }
}
mirror_enum! {
    /// How a source ended in a run.
    SourceStatus <=> core::SourceStatus {
        Done, MissingKey, KeyRefused, Offline, Cancelled, Metered, RateLimited,
        Unavailable, QuotaReached
    }
}

mirror_enum! {
    /// What one source is doing in a run.
    SourceState <=> core::SourceState {
        Running, WaitingForWifi, QuotaReached, RateLimited, Unavailable, Done, Failed, Cancelled
    }
}

/// A game a source asked about and did not find.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UnmatchedGame {
    /// The game, as the library lists it (console, title, art).
    pub game: GameEntry,
    /// When the source was asked, Unix seconds.
    pub checked_at: i64,
}

impl From<core::UnmatchedGame> for UnmatchedGame {
    /// One to one.
    fn from(g: core::UnmatchedGame) -> Self {
        UnmatchedGame {
            game: g.game.into(),
            checked_at: g.checked_at,
        }
    }
}

/// The user's choices for the metadata orchestrator (the SteamGridDB key is kept apart).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MetaConfig {
    /// The sources, first asked first.
    pub sources_order: Vec<MetaSource>,
    /// The sources switched off.
    pub disabled_sources: Vec<MetaSource>,
    /// The mode of "Run now".
    pub mode: MetaMode,
    /// The fields of the `ChosenFields` mode.
    pub chosen_fields: Vec<FillField>,
    /// Download only on an unmetered connection.
    pub wifi_only: bool,
}

/// What one source did in a run.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SourceReport {
    /// The source.
    pub source: MetaSource,
    /// How it ended.
    pub status: SourceStatus,
    /// Games it knew.
    pub matched: u32,
    /// Of those, the games it knew only by their name (no checksum matched).
    pub by_name: u32,
    /// Fields it wrote (text and images).
    pub filled: u32,
    /// Games it had nothing for.
    pub not_found: u32,
    /// Games or platforms that failed.
    pub failed: u32,
}

/// The result of a metadata run.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MetaReport {
    /// Games the run covered.
    pub games: u32,
    /// One entry per source asked or left out for the connection.
    pub sources: Vec<SourceReport>,
}

/// What starts a metadata run.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum MetaTrigger {
    /// The user's "Run now": one game, one platform, or the whole library when both are `None`.
    Manual {
        /// Canonical platform id.
        platform: Option<String>,
        /// Game row id (wins over the platform).
        game_id: Option<i64>,
    },
    /// A scan added games at or after this Unix time (seconds).
    AfterScan {
        /// When the scan started.
        since: i64,
    },
    /// The checksum hashing finished.
    AfterHashing,
}

impl From<MetaTrigger> for core::MetaTrigger {
    /// One to one.
    fn from(trigger: MetaTrigger) -> Self {
        match trigger {
            MetaTrigger::Manual {
                game_id: Some(id), ..
            } => core::MetaTrigger::Manual(core::ScrapeTarget::Game(id)),
            MetaTrigger::Manual {
                platform: Some(p), ..
            } => core::MetaTrigger::Manual(core::ScrapeTarget::Platform(p)),
            MetaTrigger::Manual { .. } => core::MetaTrigger::Manual(core::ScrapeTarget::All),
            MetaTrigger::AfterScan { since } => core::MetaTrigger::AfterScan(since),
            MetaTrigger::AfterHashing => core::MetaTrigger::AfterHashing,
        }
    }
}

/// The report of a source the user can order, `None` for any other.
fn report_of(r: core::SourceReport) -> Option<SourceReport> {
    Some(SourceReport {
        source: MetaSource::from_core(r.source)?,
        status: r.status.into(),
        matched: r.matched,
        by_name: r.by_name,
        filled: r.filled,
        not_found: r.not_found,
        failed: r.failed,
    })
}

/// The sources of a core list the user can order.
fn sources_of(list: &[ScraperSource]) -> Vec<MetaSource> {
    list.iter()
        .filter_map(|s| MetaSource::from_core(*s))
        .collect()
}

#[uniffi::export]
impl Core {
    /// The user's choices for the metadata sources.
    pub fn metadata_config(&self) -> Res<MetaConfig> {
        let c = self.service().scraper_config()?;
        Ok(MetaConfig {
            sources_order: sources_of(&c.sources_order),
            disabled_sources: sources_of(&c.disabled_sources),
            mode: c.mode.into(),
            chosen_fields: c.chosen_fields.into_iter().map(Into::into).collect(),
            wifi_only: c.wifi_only,
        })
    }

    /// Saves the user's choices (the SteamGridDB key stays as it is).
    pub fn set_metadata_config(&self, config: MetaConfig) -> Res<()> {
        let mut saved = self.service().scraper_config()?;
        saved.sources_order = config.sources_order.iter().map(|s| s.to_core()).collect();
        saved.disabled_sources = config
            .disabled_sources
            .iter()
            .map(|s| s.to_core())
            .collect();
        saved.mode = config.mode.into();
        saved.chosen_fields = config.chosen_fields.into_iter().map(Into::into).collect();
        saved.wifi_only = config.wifi_only;
        Ok(self.service().set_scraper_config(&saved)?)
    }

    /// The games `source` did not find, by console and title (from what it remembers of its
    /// last runs).
    pub fn unmatched_games(&self, source: MetaSource) -> Res<Vec<UnmatchedGame>> {
        let games = self.service().unmatched_games(source.to_core())?;
        Ok(games.into_iter().map(Into::into).collect())
    }

    /// Runs the metadata sources a trigger asks, in the user's order. `unmetered` says whether
    /// the connection is unmetered (the core decides whether to download). Blocks: call it off
    /// the main thread.
    pub fn run_metadata(
        &self,
        trigger: MetaTrigger,
        unmetered: bool,
        listener: Arc<dyn ScrapeListener>,
    ) -> Res<MetaReport> {
        let report = self.service().run_metadata(
            &trigger.into(),
            unmetered,
            &UreqClient::new(),
            &Bridge(listener),
        )?;
        Ok(MetaReport {
            games: report.games,
            sources: report.sources.into_iter().filter_map(report_of).collect(),
        })
    }
}
