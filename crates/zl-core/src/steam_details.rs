//! Details of Steam games from the public store (no key): description, release date,
//! developers, publishers, genres, Metacritic score, screenshots saved next to the other
//! downloaded media, the first trailer kept as an address to stream, and the library art Steam
//! shows for the app (cover, hero, logo) from its public media host (RF-67).
//!
//! Only games with a `steamappid` tag are asked, and only when the run's policy lets the store
//! write a field the game lacks (by default the empty ones; see `crate::fill`), so metadata from
//! ES-DE and the user's own edits (kept as overrides) are never replaced. The answer is
//! remembered per game, so a game the store has nothing for is not asked again at every run. The
//! store limits how fast it may be asked: the run waits between games, stops on cancel, and stops
//! as offline after a few failures in a row. The network is never used while the database is
//! locked.

use std::path::PathBuf;
use std::time::Duration;

use zl_config::steam as cfg;
use zl_db::{MediaKind, MediaSource, NewMedia, ScraperSource};
use zl_meta::{Field, FillPolicy};
use zl_net::HttpClient;
use zl_steam::{SteamError, SteamStore, StoreApp};

use crate::art_files::{ArtFile, ArtHome};
use crate::error::CoreError;
use crate::fill::{Fill, TextValues};
use crate::libretro::now_secs;
use crate::scrape::{ImageScrapeReport, ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::types::GameEntry;
use crate::Service;

/// Tag of a Steam tag file. A format fact.
const STEAM_TAG: &str = "steamappid";

/// Failed games in a row after which the run stops as offline.
const OFFLINE_AFTER_FAILURES: u32 = 3;

/// The fields a store page can fill.
const STORE_FIELDS: [Field; 6] = [
    Field::Description,
    Field::ReleaseDate,
    Field::Developer,
    Field::Publisher,
    Field::Genres,
    Field::Rating,
];

/// The file of each kind of library art under `<base>/<appid>/`, best first. A format fact of
/// the Steam media host: the tall cover at double then single size, the wide hero, the logo.
const LIBRARY_ART: [(MediaKind, &[&str]); 3] = [
    (
        MediaKind::Icon,
        &["library_600x900_2x.jpg", "library_600x900.jpg"],
    ),
    (MediaKind::Hero, &["library_hero.jpg"]),
    (MediaKind::Logo, &["logo.png"]),
];

/// Where the library art is kept and what it is called in the media table.
const STEAM_ART: ArtHome = ArtHome {
    source: MediaSource::Steam,
    folder: "steam",
};

/// What happened to one game.
enum Outcome {
    /// It is not a Steam game, or it has a description already.
    Skipped,
    /// The store has no page for it.
    NotFound,
    /// Details saved, with this many screenshots.
    Saved(u32),
}

/// Whether `url` is an HTTPS address on the store's media hosts.
fn on_steam_cdn(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    host.ends_with(cfg::STEAM_MEDIA_HOST_SUFFIX)
}

/// The text a store page gives.
fn values_of(app: &StoreApp) -> TextValues {
    TextValues {
        description: app.description.clone(),
        release_date: app.release_date.clone(),
        developer: app.developer.clone(),
        publisher: app.publisher.clone(),
        genres: app.genres.clone(),
        rating: app.rating,
        ..TextValues::default()
    }
}

impl Service {
    /// Fetches the store details of the Steam games of `target` that have no description,
    /// waiting `pause` between games. `complete` counts the games skipped (no Steam id, or a
    /// description already there), `images` the screenshots saved.
    pub fn fetch_steam_details(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        pause: Duration,
    ) -> Result<ImageScrapeReport, CoreError> {
        let fill = Fill::new(FillPolicy::missing_only());
        self.fetch_steam_details_with(target, http, progress, pause, &fill)
    }

    /// [`Service::fetch_steam_details`] under the policy of `fill`.
    pub(crate) fn fetch_steam_details_with(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        pause: Duration,
        fill: &Fill,
    ) -> Result<ImageScrapeReport, CoreError> {
        let games = self.target_games(target)?;
        let mut report = ImageScrapeReport {
            games: u32::try_from(games.len()).unwrap_or(u32::MAX),
            ..ImageScrapeReport::default()
        };
        let store = SteamStore::new(http);
        let mut failures_in_row = 0;
        for (index, game) in games.iter().enumerate() {
            if progress.is_cancelled() {
                report.stopped = Some(ScrapeStop::Cancelled);
                break;
            }
            let asked = match self.details_of(&store, http, game, fill) {
                Ok(outcome) => {
                    failures_in_row = 0;
                    count(&mut report, &outcome);
                    !matches!(outcome, Outcome::Skipped)
                }
                Err(_) => {
                    report.failed += 1;
                    failures_in_row += 1;
                    true
                }
            };
            if failures_in_row >= OFFLINE_AFTER_FAILURES {
                report.stopped = Some(ScrapeStop::Offline);
                break;
            }
            let done = u32::try_from(index + 1).unwrap_or(u32::MAX);
            progress.on_game(done, report.games);
            if asked && index + 1 < games.len() && !pause.is_zero() {
                std::thread::sleep(pause);
            }
        }
        Ok(report)
    }

    /// The Steam app id of a game when the run may ask the store about it: it has a Steam tag,
    /// the store could write a field of it, and (unless the run asks again) the store was not
    /// asked about it before.
    fn wants_details(&self, game: &GameEntry, fill: &Fill) -> Result<Option<u32>, CoreError> {
        let tags = self.db().game_tags(game.id)?;
        let Some((_, value)) = tags.into_iter().find(|(k, _)| k == STEAM_TAG) else {
            return Ok(None);
        };
        let source = ScraperSource::SteamStore.as_str();
        let asked = self.db().meta_lookups(source)?.contains_key(&game.id);
        let wanted = self.text_wanted(game.id, &STORE_FIELDS, fill)?
            || !self.wanted_art(game.id, fill)?.is_empty();
        if (asked && !fill.asks_again()) || !wanted {
            return Ok(None);
        }
        Ok(value.trim().parse().ok())
    }

    /// Keeps the first trailer of a page that is on the store's hosts, as an address to stream
    /// (trailers are not downloaded). A local video imported from ES-DE stays first.
    fn save_trailer(&self, game_id: i64, app: &StoreApp) {
        let Some(url) = app.trailers.iter().find(|u| on_steam_cdn(u)) else {
            return;
        };
        let row = NewMedia {
            game_id,
            kind: MediaKind::Video,
            path: url.clone(),
            source: MediaSource::Steam,
            edit: None,
        };
        // A failed write only means the game has no trailer.
        let _ = self.db().add_media(&row);
    }

    /// Asks the store about one game and saves what it says.
    fn details_of(
        &self,
        store: &SteamStore<'_>,
        http: &dyn HttpClient,
        game: &GameEntry,
        fill: &Fill,
    ) -> Result<Outcome, SteamError> {
        let source = ScraperSource::SteamStore;
        let database = || SteamError::Parse("database".into());
        let appid = match self.wants_details(game, fill) {
            Ok(Some(appid)) => appid,
            Ok(None) => return Ok(Outcome::Skipped),
            Err(_) => return Err(database()),
        };
        let found = store.app(appid)?;
        let record = |matched| {
            let db = self.db();
            db.record_meta_lookup(game.id, source.as_str(), matched, now_secs())
        };
        record(found.is_some()).map_err(|_| database())?;
        let Some(app) = found else {
            return Ok(Outcome::NotFound);
        };
        self.apply_text(game.id, source, &values_of(&app), fill)
            .map_err(|_| database())?;
        self.save_trailer(game.id, &app);
        let shots = self.save_screenshots(http, game.id, appid, &app);
        Ok(Outcome::Saved(
            shots + self.save_library_art(http, game, appid, fill),
        ))
    }

    /// Downloads the screenshots of a page that are on the store's hosts; returns how many
    /// were saved. A screenshot that fails is skipped, the others are still saved.
    fn save_screenshots(
        &self,
        http: &dyn HttpClient,
        game_id: i64,
        appid: u32,
        app: &StoreApp,
    ) -> u32 {
        let dir = self.steam_media_dir(appid);
        if std::fs::create_dir_all(&dir).is_err() {
            return 0;
        }
        let mut saved = 0;
        for (n, url) in app
            .screenshots
            .iter()
            .filter(|u| on_steam_cdn(u))
            .enumerate()
        {
            let Ok(bytes) =
                http.get_bytes(url, &[("User-Agent", zl_config::media::HTTP_USER_AGENT)])
            else {
                continue;
            };
            let path = dir.join(format!("{n}.jpg"));
            if bytes.is_empty() || std::fs::write(&path, &bytes).is_err() {
                continue;
            }
            let row = NewMedia {
                game_id,
                kind: MediaKind::Screenshot,
                path: path.to_string_lossy().into_owned(),
                source: MediaSource::Steam,
                edit: None,
            };
            if self.db().add_media(&row).is_ok() {
                saved += 1;
            }
        }
        saved
    }

    /// Downloads the library art of `appid` for the kinds the run may write (the first file of
    /// a kind that the host has); returns how many pictures were saved. A kind the host lacks is
    /// left to the other sources.
    fn save_library_art(
        &self,
        http: &dyn HttpClient,
        game: &GameEntry,
        appid: u32,
        fill: &Fill,
    ) -> u32 {
        let Ok(wanted) = self.wanted_art(game.id, fill) else {
            return 0;
        };
        let headers = [("User-Agent", zl_config::media::HTTP_USER_AGENT)];
        let mut saved = 0;
        for (kind, replaces) in wanted {
            let Some((_, files)) = LIBRARY_ART.iter().find(|(k, _)| *k == kind) else {
                continue;
            };
            for file in *files {
                let url = format!("{}/{appid}/{file}", cfg::STEAM_LIBRARY_ART_BASE);
                let art = ArtFile {
                    game,
                    kind,
                    url: &url,
                    number: 0,
                    replaces,
                };
                if self
                    .save_downloaded(http, STEAM_ART, &art, &headers)
                    .is_ok()
                {
                    fill.wrote(game.id, art_field(kind));
                    saved += 1;
                    break;
                }
            }
        }
        saved
    }

    /// The folder of the downloaded store media of one app.
    fn steam_media_dir(&self, appid: u32) -> PathBuf {
        self.data_dir
            .join(cfg::STEAM_MEDIA_FOLDER)
            .join(appid.to_string())
    }
}

/// The field of a kind of library art.
fn art_field(kind: MediaKind) -> Field {
    match kind {
        MediaKind::Hero => Field::Hero,
        MediaKind::Logo => Field::Logo,
        _ => Field::Cover,
    }
}

/// Adds one game's outcome to the report.
fn count(report: &mut ImageScrapeReport, outcome: &Outcome) {
    match outcome {
        Outcome::Skipped => report.complete += 1,
        Outcome::NotFound => report.not_found += 1,
        Outcome::Saved(n) => {
            report.updated += 1;
            report.images += n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::on_steam_cdn;

    /// Only HTTPS on the store's own hosts, checked on the host and not on the path.
    #[test]
    fn media_must_come_from_the_store() {
        assert!(on_steam_cdn("https://shared.akamai.steamstatic.com/a.jpg"));
        assert!(!on_steam_cdn("http://shared.akamai.steamstatic.com/a.jpg"));
        assert!(!on_steam_cdn(
            "https://evil.example/x.steamstatic.com/a.jpg"
        ));
        assert!(!on_steam_cdn("https://steamstatic.com.evil.example/a.jpg"));
    }
}
