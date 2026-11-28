//! Online game art and metadata: the fill policy and matching rules (the orchestrator that runs them
//! is in `zl-core`) and one module per source under `sources`. SteamGridDB gives covers, heroes and logos
//! (`sources::steamgriddb`); libretro-database gives names, year, developer, publisher and genre by
//! ROM digest, offline once downloaded (`sources::libretro`); HowLongToBeat gives the times to
//! beat a game (`sources::hltb`); ScreenScraper gives texts and art by digest and file name
//! (`sources::screenscraper`); Switch games get text and art without an account from titledb and
//! Nintendo of Europe's store search (`sources::switch`); GameTDB gives Wii, GameCube, Wii U, DS,
//! 3DS and PlayStation 3 games their texts by the game id of the disc (`sources::gametdb`); the
//! libretro thumbnail server gives covers by name (`sources::thumbnails`). Text metadata also comes
//! from ES-DE `gamelist.xml` files, read by `zl-media`.

#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

pub mod error;
pub mod matching;
pub mod policy;
pub mod sources;

pub use error::MetaError;
pub use matching::{Matcher, MatcherOptions};
pub use policy::{
    decide, default_source_priority, needs_network, normalize_order, plan_sources, Current, Field,
    FillPolicy, SourcePlan,
};
pub use sources::gametdb::cache::GameTdbCache;
pub use sources::gametdb::dumps::Dump as GameTdbDump;
pub use sources::gametdb::entry::{language_order, GameTdbEntry};
pub use sources::gametdb::header::{game_id as game_id_in, meta_xml_id};
pub use sources::gametdb::index::GameTdbIndex;
pub use sources::gametdb::ps3::{name_serial, sfo_serial};
pub use sources::hltb::choose::{choose, Choice};
pub use sources::hltb::client::{HltbClient, Pacing};
pub use sources::hltb::platform::site_platform;
pub use sources::hltb::{HltbInfo, HltbItem};
pub use sources::libretro::{system_of, Index, LibretroDb, LibretroEntry, NameMatch, RomKey};
pub use sources::screenscraper::{
    parse::parse_answer, systems::system_id as screenscraper_system,
    Account as ScreenScraperAccount, Answer as ScreenScraperAnswer,
    Developer as ScreenScraperDeveloper, Failure as ScreenScraperFailure,
    Game as ScreenScraperGame, Query as ScreenScraperQuery, Quota as ScreenScraperQuota,
    ScreenScraper,
};
pub use sources::steamgriddb::{pick_game, pick_image, SgdbGame, SgdbImage, SteamGridDb};
pub use sources::switch::cache::{file_for_language, TitledbCache};
pub use sources::switch::index::SwitchIndex;
pub use sources::switch::nintendo_eu::{pick_entry, NintendoEntry, NintendoEu};
pub use sources::switch::titledb::{on_eshop_host, SwitchGame};
pub use sources::thumbnails::{fetch_image, thumb_url, ThumbIndex, ThumbKind, Thumbnails};
