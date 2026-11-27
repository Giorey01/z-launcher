//! Online game art and metadata. SteamGridDB gives covers, heroes and logos
//! (`sources::steamgriddb`); libretro-database gives names, year, developer, publisher and genre by
//! ROM digest, offline once downloaded (`sources::libretro`). Text metadata also comes from ES-DE
//! `gamelist.xml` files, read by `zl-media`.

#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

pub mod error;
pub mod policy;
pub mod sources;

pub use error::MetaError;
pub use policy::{
    decide, default_source_priority, needs_network, normalize_order, plan_sources, Current, Field,
    FillPolicy, SourcePlan,
};
pub use sources::libretro::{system_of, Index, LibretroDb, LibretroEntry, NameMatch, RomKey};
pub use sources::steamgriddb::{pick_game, pick_image, SgdbGame, SgdbImage, SteamGridDb};
