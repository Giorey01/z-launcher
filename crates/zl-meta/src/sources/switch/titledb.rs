//! Reading titledb: one language file is a JSON object of every title the eShop lists (base
//! games, updates, DLC, demos), tens of megabytes. It is read as a stream, one title at a time,
//! so the whole document is never in memory; only the base games are kept.
//!
//! The matching facts are those of the catalogue: a title id is 16 hex digits and a base game's
//! ends in `000`; demos are left out; the name carries trademark signs that no file name has.
//! The cases are table-driven from `fixtures/titledb/`.

use std::fmt;
use std::io::Read;

use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use zl_config::switch as cfg;

use crate::error::MetaError;

/// The release date as the file spells it: a number (`20170303`) or a string.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawDate {
    /// `20170303`.
    Number(u64),
    /// `"20170303"` or anything else.
    Text(String),
}

/// One title as the file lists it; only the fields the launcher uses.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawEntry {
    /// 16 hex digits.
    id: Option<String>,
    /// Name with trademark signs.
    name: Option<String>,
    /// A demo of a game.
    is_demo: Option<bool>,
    /// Publisher.
    publisher: Option<String>,
    /// Developer.
    developer: Option<String>,
    /// Release date.
    release_date: Option<RawDate>,
    /// Genres in the file's language.
    category: Option<Vec<String>>,
    /// Number of players.
    number_of_players: Option<u32>,
    /// Synopsis.
    description: Option<String>,
    /// Icon address.
    icon_url: Option<String>,
    /// Banner address.
    banner_url: Option<String>,
    /// Screenshot addresses.
    screenshots: Option<Vec<String>>,
}

/// A base game of titledb, with the fields the launcher fills.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SwitchGame {
    /// The base title id, 16 upper-case hex digits.
    pub title_id: String,
    /// Name without trademark signs.
    pub title: String,
    /// Publisher.
    pub publisher: Option<String>,
    /// Developer.
    pub developer: Option<String>,
    /// Release date, `YYYY-MM-DD` when the file gives a full date.
    pub released: Option<String>,
    /// Genres.
    pub genres: Vec<String>,
    /// Number of players.
    pub players: Option<u32>,
    /// Synopsis.
    pub description: Option<String>,
    /// Icon address on the eShop's host.
    pub icon: Option<String>,
    /// Banner address on the eShop's host.
    pub banner: Option<String>,
    /// Screenshot addresses on the eShop's host, at most `SWITCH_MAX_SCREENSHOTS`.
    pub screenshots: Vec<String>,
}

/// The name without trademark and copyright signs and with single spaces.
pub fn strip_marks(name: &str) -> String {
    let bare: String = name
        .chars()
        .filter(|c| !matches!(c, '\u{2122}' | '\u{AE}' | '\u{A9}'))
        .collect();
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `id` is the title id of a base game: 16 hex digits ending in `000`. The strict shape
/// matters: the id becomes a file name.
pub fn is_base_title_id(id: &str) -> bool {
    id.len() == 16 && id.ends_with("000") && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A date as `YYYY-MM-DD` when it is eight digits, else as it is; `None` for a blank.
fn iso_date(raw: &RawDate) -> Option<String> {
    let text = match raw {
        RawDate::Number(0) => return None,
        RawDate::Number(n) => n.to_string(),
        RawDate::Text(t) => t.trim().to_string(),
    };
    if text.is_empty() {
        return None;
    }
    if text.len() == 8 && text.bytes().all(|b| b.is_ascii_digit()) {
        return Some(format!("{}-{}-{}", &text[..4], &text[4..6], &text[6..]));
    }
    Some(text)
}

/// Whether `url` is an HTTPS address on the eShop's media host (the host is compared whole, so a
/// look-alike path or subdomain does not pass).
pub fn on_eshop_host(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
        .is_some_and(|host| host == cfg::ESHOP_MEDIA_HOST)
}

/// The text with a visible character, or `None`.
fn held(text: Option<String>) -> Option<String> {
    text.filter(|t| !t.trim().is_empty())
}

/// The address when it is on the eShop's host.
fn eshop(url: Option<String>) -> Option<String> {
    url.filter(|u| on_eshop_host(u))
}

/// The base game a raw entry describes, `None` for updates, DLC, demos and nameless entries.
fn game_of(raw: RawEntry) -> Option<SwitchGame> {
    let title_id = raw.id?.to_ascii_uppercase();
    let title = strip_marks(raw.name.as_deref()?);
    if !is_base_title_id(&title_id) || raw.is_demo == Some(true) || title.is_empty() {
        return None;
    }
    Some(SwitchGame {
        title_id,
        title,
        publisher: held(raw.publisher),
        developer: held(raw.developer),
        released: raw.release_date.as_ref().and_then(iso_date),
        genres: raw.category.unwrap_or_default(),
        players: raw.number_of_players,
        description: held(raw.description),
        icon: eshop(raw.icon_url),
        banner: eshop(raw.banner_url),
        screenshots: raw
            .screenshots
            .unwrap_or_default()
            .into_iter()
            .filter(|u| on_eshop_host(u))
            .take(cfg::SWITCH_MAX_SCREENSHOTS)
            .collect(),
    })
}

/// Walks the entries of the top-level object one at a time and hands each base game to `sink`.
struct Entries<'a, F> {
    /// Receives each base game; an `Err` stops the read.
    sink: &'a mut F,
}

impl<'de, F: FnMut(SwitchGame) -> Result<(), MetaError>> Visitor<'de> for Entries<'_, F> {
    type Value = ();

    /// What the visitor expects, for the error message.
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object of titles")
    }

    /// Reads key and value pairs without keeping any.
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while map.next_key::<IgnoredAny>()?.is_some() {
            let raw: RawEntry = map.next_value()?;
            if let Some(game) = game_of(raw) {
                (self.sink)(game).map_err(|e| serde::de::Error::custom(e.to_string()))?;
            }
        }
        Ok(())
    }
}

impl<'de, F: FnMut(SwitchGame) -> Result<(), MetaError>> DeserializeSeed<'de> for Entries<'_, F> {
    type Value = ();

    /// Reads the top-level object.
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_map(self)
    }
}

/// Reads a titledb language file from `reader` as a stream and calls `sink` for each base game,
/// in file order. Returns how many were given. The document is never held whole.
pub fn read_games<R: Read, F: FnMut(SwitchGame) -> Result<(), MetaError>>(
    reader: R,
    mut sink: F,
) -> Result<usize, MetaError> {
    let mut count = 0;
    let mut counting = |game: SwitchGame| {
        count += 1;
        sink(game)
    };
    let mut de = serde_json::Deserializer::from_reader(reader);
    Entries {
        sink: &mut counting,
    }
    .deserialize(&mut de)
    .map_err(|_| MetaError::Parse("titledb".into()))?;
    de.end().map_err(|_| MetaError::Parse("titledb".into()))?;
    Ok(count)
}
