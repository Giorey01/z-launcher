//! Art of Nintendo Switch games from Nintendo of Europe's public store search, as a fallback.
//!
//! The second half of the Switch source (`switch_meta` is the first), for the games titledb does
//! not know and that still lack a cover or a hero. Games are asked one at a time, with a pause
//! between them: the endpoint states no limit and is not a service for apps. The square key art
//! becomes the cover and the 16:9 one the hero, as the run's policy allows. The answer is
//! remembered per game; "no match" is asked again only after a long time. The network is never
//! used while the database is locked.

use std::time::Duration;

use zl_config::switch as cfg;
use zl_db::{MediaKind, ScraperSource};
use zl_meta::{pick_entry, NintendoEntry, NintendoEu};
use zl_net::HttpClient;

use crate::art_files::ArtFile;
use crate::error::CoreError;
use crate::fill::Fill;
use crate::libretro::now_secs;
use crate::scrape::{art_field, ImageScrapeReport, ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::switch_meta::{SwitchEntry, OFFLINE_AFTER_FAILURES};
use crate::Service;

/// The address of the art of a kind in an entry.
fn art_of(entry: &NintendoEntry, kind: MediaKind) -> Option<&str> {
    match kind {
        MediaKind::Icon => entry.square.as_deref(),
        MediaKind::Hero => entry.wide.as_deref(),
        _ => None,
    }
}

impl Service {
    /// Fills the cover and hero of the Switch games of `target` that titledb does not know from
    /// the store search under the policy of `fill`, waiting `pause` between games. `updated`
    /// counts the games the search knew, `images` the files saved, `complete` the games left alone.
    pub(crate) fn fill_from_nintendo_eu(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        pause: Duration,
        fill: &Fill,
    ) -> Result<ImageScrapeReport, CoreError> {
        let games = self.switch_games(target)?;
        let mut report = ImageScrapeReport {
            games: u32::try_from(games.len()).unwrap_or(u32::MAX),
            ..ImageScrapeReport::default()
        };
        let titledb = self.db().meta_lookups(ScraperSource::Switch.as_str())?;
        let asked = self.db().meta_lookups(cfg::NINTENDO_EU_LOOKUP)?;
        let (store, now) = (NintendoEu::new(http), now_secs());
        let mut failures_in_row = 0;
        for (n, entry) in games.iter().enumerate() {
            if progress.is_cancelled() {
                report.stopped = Some(ScrapeStop::Cancelled);
                break;
            }
            let id = entry.game.id;
            let settled = asked.get(&id).is_some_and(|r| {
                !fill.asks_again()
                    && (r.matched || now - r.checked_at < cfg::NINTENDO_EU_RETRY_SECS)
            });
            // Only a game titledb answered "no match" for is asked here.
            let unknown = titledb.get(&id).is_some_and(|r| !r.matched);
            let art = self.wanted_art(id, fill)?;
            if settled || !unknown || art.is_empty() {
                report.complete += 1;
            } else {
                let ok = self.eu_game((&store, http), entry, &art, fill, &mut report)?;
                failures_in_row = if ok { 0 } else { failures_in_row + 1 };
                if n + 1 < games.len() && !pause.is_zero() {
                    std::thread::sleep(pause);
                }
            }
            if failures_in_row >= OFFLINE_AFTER_FAILURES {
                report.stopped = Some(ScrapeStop::Offline);
                break;
            }
            progress.on_game(u32::try_from(n + 1).unwrap_or(u32::MAX), report.games);
        }
        Ok(report)
    }

    /// Asks the search about one game and saves the art it gives for the kinds in `art`. False
    /// when the search or a download failed.
    fn eu_game(
        &self,
        (store, http): (&NintendoEu<'_>, &dyn HttpClient),
        entry: &SwitchEntry,
        art: &[(MediaKind, bool)],
        fill: &Fill,
        report: &mut ImageScrapeReport,
    ) -> Result<bool, CoreError> {
        let id = entry.game.id;
        let Ok(found) = store.search(&entry.game.display_title) else {
            report.failed += 1;
            return Ok(false);
        };
        let names = entry.names();
        let picked = pick_entry(&found, entry.title_id.as_deref(), &names);
        self.db()
            .record_meta_lookup(id, cfg::NINTENDO_EU_LOOKUP, picked.is_some(), now_secs())?;
        let Some(picked) = picked else {
            report.not_found += 1;
            return Ok(true);
        };
        let mut saved = 0;
        let mut failed = false;
        for (kind, replaces) in art {
            let Some(url) = art_of(picked, *kind) else {
                continue;
            };
            let file = ArtFile {
                game: &entry.game,
                kind: *kind,
                url,
                number: 0,
                replaces: *replaces,
            };
            if url.starts_with(cfg::NINTENDO_EU_MEDIA_PREFIX)
                && self.save_switch_art(http, &file).is_ok()
            {
                fill.wrote(id, art_field(*kind));
                saved += 1;
            } else {
                failed = true;
            }
        }
        report.updated += 1;
        report.images += saved;
        report.failed += u32::from(failed);
        Ok(!failed)
    }
}
