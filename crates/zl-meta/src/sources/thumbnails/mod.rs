//! libretro-thumbnails as an art source: box art, title screens and in-game snapshots, one PNG
//! each, named after the catalogue (no-intro and Redump) name of the game. No account needed.
//!
//! `naming` is the file-name rule and the addresses, `listing` reads and keeps the index page of
//! a folder, `choose` finds a game's image among the names of a folder. A game the catalogue
//! matched is asked for by that name straight away; any other is looked for in the listing.

pub mod choose;
pub mod listing;
pub mod naming;

use std::path::Path;

use zl_config::thumbnails as cfg;
use zl_db::MediaKind;
use zl_net::{HttpClient, HttpError};

pub use choose::ThumbIndex;
pub use naming::{thumb_file_name, thumb_url};

use crate::error::MetaError;
use listing::ListingCache;

/// The three kinds of image of a system folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThumbKind {
    /// The box art: the cover.
    Boxart,
    /// The title screen.
    Title,
    /// An in-game snapshot.
    Snap,
}

impl ThumbKind {
    /// Every kind, in the order a game's images are asked.
    pub const ALL: [ThumbKind; 3] = [ThumbKind::Boxart, ThumbKind::Title, ThumbKind::Snap];

    /// The name of the folder of this kind.
    pub fn folder(self) -> &'static str {
        match self {
            ThumbKind::Boxart => cfg::KIND_BOXARTS,
            ThumbKind::Title => cfg::KIND_TITLES,
            ThumbKind::Snap => cfg::KIND_SNAPS,
        }
    }

    /// The kind of media the image is in the library: the cover for a box, a screenshot for a
    /// title screen or a snapshot.
    pub fn media_kind(self) -> MediaKind {
        match self {
            ThumbKind::Boxart => MediaKind::Icon,
            ThumbKind::Title => MediaKind::Screenshot,
            ThumbKind::Snap => MediaKind::Screenshot,
        }
    }
}

/// The source: the listings of the folders, kept on disk.
pub struct Thumbnails<'a> {
    /// The listings on disk, refreshed through the network.
    listings: ListingCache<'a>,
}

impl<'a> Thumbnails<'a> {
    /// A source that keeps its listings in `cache_dir`, at time `now` (Unix seconds).
    pub fn new(http: &'a dyn HttpClient, cache_dir: &Path, now: i64) -> Self {
        Self {
            listings: ListingCache::new(http, cache_dir, now),
        }
    }

    /// The images of the folder of `kind` in `system`, and when the listing was read. `Ok(None)`
    /// when the server has no such folder; an error when it cannot be had at all, so the caller
    /// does not take it for "no image".
    pub fn index_for(
        &self,
        system: &str,
        kind: ThumbKind,
    ) -> Result<Option<(ThumbIndex, i64)>, MetaError> {
        let listing = self.listings.fetch(system, kind.folder())?;
        if listing.names.is_empty() {
            return Ok(None);
        }
        Ok(Some((
            ThumbIndex::build(&listing.names),
            listing.fetched_at,
        )))
    }
}

/// Downloads the image at `url`; `Ok(None)` when the server does not have it (404).
pub fn fetch_image(http: &dyn HttpClient, url: &str) -> Result<Option<Vec<u8>>, MetaError> {
    match http.get_bytes(url, &[("User-Agent", zl_config::media::HTTP_USER_AGENT)]) {
        Ok(bytes) if bytes.is_empty() => Ok(None),
        Ok(bytes) => Ok(Some(bytes)),
        Err(HttpError::Status(404)) => Ok(None),
        Err(e) => Err(MetaError::Network(e.to_string())),
    }
}
