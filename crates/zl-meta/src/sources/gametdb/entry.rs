//! One game of a GameTDB dump, as kept in the index, and how its localised text is chosen.
//!
//! The rule of the project: the title and the synopsis come in the first language of the
//! caller's list that has them (Italian, then the language of the app, then English).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One `<game>` of a dump: only what the launcher uses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameTdbEntry {
    /// The game id (`RMGE01`, `ADME`, `BLES01234`).
    pub id: String,
    /// Title per language code (`EN`, `IT`, ...); empty titles are left out.
    pub titles: BTreeMap<String, String>,
    /// Synopsis per language code; empty ones are left out.
    pub synopses: BTreeMap<String, String>,
    /// Developer.
    pub developer: Option<String>,
    /// Publisher.
    pub publisher: Option<String>,
    /// Release year.
    pub year: Option<u16>,
    /// Release month, 1 to 12.
    pub month: Option<u8>,
    /// Release day, 1 to 31.
    pub day: Option<u8>,
    /// Genres as the dump lists them (lower case), the `demo` marker left out.
    pub genres: Vec<String>,
    /// Most players the game supports, any mode.
    pub players: Option<u8>,
}

/// The text of `map` in the first of `langs` that has it.
fn first_in(map: &BTreeMap<String, String>, langs: &[String]) -> Option<String> {
    langs.iter().find_map(|l| map.get(l)).cloned()
}

impl GameTdbEntry {
    /// The title in the first of `langs` that has one, else the English one, else any.
    pub fn title_in(&self, langs: &[String]) -> Option<String> {
        first_in(&self.titles, langs)
            .or_else(|| self.titles.get("EN").cloned())
            .or_else(|| self.titles.values().next().cloned())
    }

    /// The synopsis in the first of `langs` that has one. A language outside the list is never
    /// used: a Japanese text is no help to a reader of Italian or English.
    pub fn synopsis_in(&self, langs: &[String]) -> Option<String> {
        first_in(&self.synopses, langs)
    }

    /// The release date as `YYYY`, `YYYY-MM` or `YYYY-MM-DD`, as precise as the dump is.
    pub fn release_date(&self) -> Option<String> {
        let year = self.year?;
        Some(match (self.month, self.day) {
            (Some(m), Some(d)) => format!("{year:04}-{m:02}-{d:02}"),
            (Some(m), None) => format!("{year:04}-{m:02}"),
            _ => format!("{year:04}"),
        })
    }

    /// The genres, capitalised, joined by a comma and a space.
    pub fn genre_text(&self) -> Option<String> {
        let genres: Vec<String> = self
            .genres
            .iter()
            .filter_map(|g| {
                let mut chars = g.chars();
                let first = chars.next()?;
                Some(first.to_uppercase().chain(chars).collect())
            })
            .collect();
        (!genres.is_empty()).then(|| genres.join(", "))
    }

    /// Fills what this entry lacks from `other` (another release of the same game): a value
    /// already here wins, texts are taken per language.
    pub fn fill_from(&mut self, other: &GameTdbEntry) {
        for (lang, text) in &other.titles {
            self.titles
                .entry(lang.clone())
                .or_insert_with(|| text.clone());
        }
        for (lang, text) in &other.synopses {
            self.synopses
                .entry(lang.clone())
                .or_insert_with(|| text.clone());
        }
        if self.developer.is_none() {
            self.developer.clone_from(&other.developer);
        }
        if self.publisher.is_none() {
            self.publisher.clone_from(&other.publisher);
        }
        if self.year.is_none() {
            (self.year, self.month, self.day) = (other.year, other.month, other.day);
        }
        if self.genres.is_empty() {
            self.genres.clone_from(&other.genres);
        }
        self.players = self.players.or(other.players);
    }
}

/// The languages to try, first wanted first: the project's preferred ones, then `app` (a code
/// such as `it` or `pt-BR`), then English; upper case, no repeats.
pub fn language_order(app: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let app = app.map(|a| {
        let code = a.split(['-', '_']).next().unwrap_or(a).to_ascii_uppercase();
        // GameTDB spells Japanese JA and Chinese ZHCN / ZHTW; Android says ja and zh.
        if code == "ZH" {
            "ZHCN".to_string()
        } else {
            code
        }
    });
    let wanted = zl_config::gametdb::GAMETDB_PREFERRED_LANGUAGES
        .iter()
        .map(|l| (*l).to_string())
        .chain(app)
        .chain(std::iter::once("EN".to_string()));
    for lang in wanted {
        if !out.contains(&lang) {
            out.push(lang);
        }
    }
    out
}
