//! Importing the text metadata of ES-DE `gamelist.xml` files: the user's own curated data, the
//! first source of the orchestrator by default.
//!
//! Games are matched to entries by ROM file name. The values go through the run's policy (see
//! `crate::fill`), so the user's overrides are never replaced; the import started from the
//! settings row replaces what is there (force), the orchestrator follows the user's mode.

use std::collections::HashSet;
use std::path::Path;

use zl_config::media::{ESDE_GAMELISTS_FOLDER, ESDE_GAMELIST_FILE};
use zl_db::ScraperSource;
use zl_media::gamelist::{parse_gamelist, GamelistEntry};
use zl_meta::FillPolicy;

use crate::error::CoreError;
use crate::fill::{Fill, TextValues};
use crate::Service;

/// What an import did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct EsdeCount {
    /// Games that matched an entry.
    pub matched: u32,
}

impl Service {
    /// Imports metadata from one ES-DE `gamelist.xml`, matching games of any platform by ROM
    /// file name. Returns how many games got metadata.
    pub fn import_esde_gamelist(&self, xml_path: &str) -> Result<u32, CoreError> {
        let fill = Fill::new(FillPolicy::force_all());
        Ok(self
            .import_gamelist_file(Path::new(xml_path), None, None, &fill)?
            .matched)
    }

    /// Imports every `gamelists/<system>/gamelist.xml` of the ES-DE folder, each one matched
    /// only against the games of the platform folder of the same name. Returns how many games
    /// got metadata; a missing folder is zero.
    pub fn import_esde_gamelists(&self) -> Result<u32, CoreError> {
        let fill = Fill::new(FillPolicy::force_all());
        Ok(self.import_esde_with(None, &fill)?.matched)
    }

    /// The import of every gamelist under the policy of `fill`, limited to the games in `only`
    /// when given.
    pub(crate) fn import_esde_with(
        &self,
        only: Option<&HashSet<i64>>,
        fill: &Fill,
    ) -> Result<EsdeCount, CoreError> {
        let root = Path::new(&self.media_sources()?.esde_root).join(ESDE_GAMELISTS_FOLDER);
        let Ok(dirs) = std::fs::read_dir(&root) else {
            return Ok(EsdeCount::default());
        };
        let mut total = EsdeCount::default();
        for dir in dirs.flatten() {
            let file = dir.path().join(ESDE_GAMELIST_FILE);
            let system = dir.file_name().to_string_lossy().to_lowercase();
            if file.is_file() {
                total.matched += self
                    .import_gamelist_file(&file, Some(&system), only, fill)?
                    .matched;
            }
        }
        Ok(total)
    }

    /// Reads one gamelist and stores the metadata of the games it names (only those of
    /// `platform`, the folder name as stored, and those in `only`, when given).
    fn import_gamelist_file(
        &self,
        file: &Path,
        platform: Option<&str>,
        only: Option<&HashSet<i64>>,
        fill: &Fill,
    ) -> Result<EsdeCount, CoreError> {
        let content = std::fs::read_to_string(file).map_err(|_| CoreError::Io)?;
        let entries = parse_gamelist(&content).map_err(|_| CoreError::InvalidInput)?;
        let games: Vec<zl_db::Game> = self
            .db()
            .query_games(&zl_db::GameQuery::default())?
            .into_iter()
            .filter(|g| platform.is_none_or(|p| g.platform_id.eq_ignore_ascii_case(p)))
            .filter(|g| only.is_none_or(|ids| ids.contains(&g.id)))
            .collect();
        let mut count = EsdeCount::default();
        for entry in entries {
            let Some(game) = games.iter().find(|g| same_stem(&g.path, &entry.path)) else {
                continue;
            };
            self.apply_text(game.id, ScraperSource::Esde, &values_of(entry), fill)?;
            count.matched += 1;
        }
        Ok(count)
    }
}

/// Whether two paths name the same file, ignoring folders, extension and case.
fn same_stem(a: &str, b: &str) -> bool {
    let stem = |p: &str| {
        Path::new(p)
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
    };
    stem(a).is_some_and(|s| Some(s) == stem(b))
}

/// The text of a gamelist entry. ES-DE dates (`20110919T000000`) become `2011-09-19` and its 0-1
/// rating becomes 0-5.
fn values_of(entry: GamelistEntry) -> TextValues {
    TextValues {
        description: entry.desc,
        release_date: entry.release_date.map(|d| esde_date(&d)),
        developer: entry.developer,
        publisher: entry.publisher,
        genres: entry.genre,
        players: entry.players.and_then(|p| p.trim().parse().ok()),
        rating: entry.rating.map(|r| r * 5.0),
        ..TextValues::default()
    }
}

/// `YYYYMMDDT...` as `YYYY-MM-DD`; anything else is kept as written.
fn esde_date(text: &str) -> String {
    let digits: String = text.chars().take(8).collect();
    if digits.len() == 8 && digits.chars().all(|c| c.is_ascii_digit()) {
        format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..8])
    } else {
        text.to_string()
    }
}
