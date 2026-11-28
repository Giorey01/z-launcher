//! Saving one downloaded picture of a game and recording it, for the sources that fetch art
//! from a public address (Switch, GameTDB, libretro-thumbnails).
//!
//! The file goes under `<data>/media/<folder>/<platform>/<kind>/`, named after the game's id (and
//! a number when a kind has several pictures). The row is recorded under the source that gave
//! it; `replaces` drops the other unprotected files of the kind, as the run's policy asked.

use std::path::{Path, PathBuf};

use zl_db::{MediaKind, MediaSource, NewMedia};
use zl_net::HttpClient;

use crate::error::CoreError;
use crate::scrape::extension_of;
use crate::types::GameEntry;
use crate::Service;

/// One picture to download for a game.
pub(crate) struct ArtFile<'a> {
    /// The game.
    pub game: &'a GameEntry,
    /// What it shows.
    pub kind: MediaKind,
    /// Where it is.
    pub url: &'a str,
    /// Its place among the pictures of the kind (0 for the first).
    pub number: usize,
    /// Whether it replaces the unprotected files of its kind.
    pub replaces: bool,
}

/// Where a source keeps its files and what it is called in the media table.
#[derive(Clone, Copy)]
pub(crate) struct ArtHome {
    /// The source recorded on the row.
    pub source: MediaSource,
    /// Folder under `media/` of the data folder.
    pub folder: &'static str,
}

impl Service {
    /// Where the file of one picture goes.
    fn art_path(&self, home: ArtHome, art: &ArtFile<'_>) -> PathBuf {
        let ext = extension_of(art.url);
        let name = if art.number == 0 {
            format!("{}.{ext}", art.game.id)
        } else {
            format!("{}_{}.{ext}", art.game.id, art.number)
        };
        self.data_dir
            .join("media")
            .join(home.folder)
            .join(&art.game.platform_id)
            .join(art.kind.as_str())
            .join(name)
    }

    /// Downloads one picture through `http` and records it. An empty answer or a file that
    /// cannot be written is an error; the database stays as it was then.
    pub(crate) fn save_downloaded(
        &self,
        http: &dyn HttpClient,
        home: ArtHome,
        art: &ArtFile<'_>,
        headers: &[(&str, &str)],
    ) -> Result<(), CoreError> {
        let bytes = http
            .get_bytes(art.url, headers)
            .map_err(|_| CoreError::Io)?;
        self.store_art_bytes(home, art, &bytes)
    }

    /// Writes the bytes of one picture already downloaded and records it, as
    /// [`Service::save_downloaded`] does. An empty picture is an error.
    pub(crate) fn store_art_bytes(
        &self,
        home: ArtHome,
        art: &ArtFile<'_>,
        bytes: &[u8],
    ) -> Result<(), CoreError> {
        if bytes.is_empty() {
            return Err(CoreError::Io);
        }
        let path = self.art_path(home, art);
        write_file(&path, bytes)?;
        let row = NewMedia {
            game_id: art.game.id,
            kind: art.kind,
            path: path.to_string_lossy().into_owned(),
            source: home.source,
            edit: None,
        };
        self.db().add_media(&row)?;
        if art.replaces {
            self.db()
                .drop_media_except(art.game.id, art.kind, home.source)?;
        }
        Ok(())
    }
}

/// Writes `bytes` to `path`, creating its folder.
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|_| CoreError::Io)?;
    }
    std::fs::write(path, bytes).map_err(|_| CoreError::Io)
}
