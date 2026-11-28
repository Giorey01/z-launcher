//! Nintendo of Europe's public store search (the one behind the search box of its site): no
//! account or key, JSON. Per game it lists the title, the systems it is sold for, a square key
//! art and a 16:9 one, and for some games the title id. It has no screenshots or text.
//!
//! The search is asked by name, one game at a time, only for Switch games titledb does not
//! know. A hit is taken by title id when the entry has one, else by an exact title on the Switch;
//! art is accepted only from Nintendo's own media address. The cases are table-driven from
//! `fixtures/nintendo-eu/`.

use serde::Deserialize;
use zl_config::media::HTTP_USER_AGENT;
use zl_config::switch as cfg;
use zl_media::normalize;
use zl_net::HttpClient;

use crate::error::MetaError;

/// The fields asked of the search.
const FIELDS: &str =
    "title,application_id_s,system_names_txt,image_url_sq_s,image_url_h16x9_s,image_url_h2x1_s";

/// One game of the search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NintendoEntry {
    /// Title in the store.
    pub title: String,
    /// 16 upper-case hex digits, when the entry has them.
    pub title_id: Option<String>,
    /// Systems it is sold for.
    pub systems: Vec<String>,
    /// Square key art.
    pub square: Option<String>,
    /// 16:9 key art.
    pub wide: Option<String>,
}

/// A document of the answer, as the endpoint spells it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Doc {
    /// Title.
    title: Option<String>,
    /// Title id.
    application_id_s: Option<String>,
    /// Systems.
    system_names_txt: Vec<String>,
    /// Square art.
    image_url_sq_s: Option<String>,
    /// 16:9 art.
    image_url_h16x9_s: Option<String>,
    /// 2:1 art, used when there is no 16:9.
    image_url_h2x1_s: Option<String>,
}

/// The documents of an answer.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Body {
    /// The `response` object.
    response: Response,
}

/// The `response` object of an answer.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Response {
    /// The games.
    docs: Vec<Doc>,
}

/// The address when it is Nintendo's own media.
fn nintendo_media(url: Option<String>) -> Option<String> {
    url.filter(|u| u.starts_with(cfg::NINTENDO_EU_MEDIA_PREFIX) && !u.contains(char::is_whitespace))
}

/// The games of an answer of the search; entries without a title are left out.
pub fn parse_answer(json: &str) -> Result<Vec<NintendoEntry>, MetaError> {
    let body: Body = serde_json::from_str(json).map_err(|_| MetaError::Parse("nintendo".into()))?;
    Ok(body
        .response
        .docs
        .into_iter()
        .filter_map(|d| {
            let title = d.title.filter(|t| !t.trim().is_empty())?;
            let title_id = d
                .application_id_s
                .filter(|id| id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(|id| id.to_ascii_uppercase());
            Some(NintendoEntry {
                title,
                title_id,
                systems: d.system_names_txt,
                square: nintendo_media(d.image_url_sq_s),
                wide: nintendo_media(d.image_url_h16x9_s.or(d.image_url_h2x1_s)),
            })
        })
        .collect())
}

/// The comparable form of a title: trademark signs and apostrophes do not matter ("Baldur's
/// Gate" and "Baldurs Gate" are equal).
fn key(title: &str) -> String {
    let bare: String = title
        .chars()
        .filter(|c| !matches!(c, '\u{2122}' | '\u{AE}' | '\u{A9}' | '\'' | '\u{2019}'))
        .collect();
    normalize(&bare)
}

/// Whether the entry is sold for the first Switch.
fn on_switch(entry: &NintendoEntry) -> bool {
    entry
        .systems
        .iter()
        .any(|s| s == cfg::NINTENDO_SYSTEM_SWITCH)
}

/// The entry for a game: the one with its title id when that is a Switch entry with art, else
/// the first Switch entry with art whose title is one of `names` once compared loosely.
pub fn pick_entry<'a>(
    entries: &'a [NintendoEntry],
    title_id: Option<&str>,
    names: &[String],
) -> Option<&'a NintendoEntry> {
    let usable = |e: &&NintendoEntry| on_switch(e) && e.square.is_some();
    let by_id = title_id.and_then(|id| {
        entries.iter().filter(usable).find(|e| {
            e.title_id
                .as_deref()
                .is_some_and(|x| x.eq_ignore_ascii_case(id))
        })
    });
    by_id.or_else(|| {
        names.iter().find_map(|name| {
            let wanted = key(name);
            (!wanted.is_empty())
                .then(|| {
                    entries
                        .iter()
                        .filter(usable)
                        .find(|e| key(&e.title) == wanted)
                })
                .flatten()
        })
    })
}

/// The search term for a name: apostrophes dropped, then letters, digits and single spaces only,
/// so a title never reads as search syntax.
fn search_term(name: &str) -> String {
    let plain: String = name
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` with every byte outside the unreserved characters of a URL as `%XX`.
fn encode_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The search over any [`HttpClient`] (the real one, or a mock in tests).
pub struct NintendoEu<'a> {
    /// Transport.
    http: &'a dyn HttpClient,
}

impl<'a> NintendoEu<'a> {
    /// A client.
    pub fn new(http: &'a dyn HttpClient) -> Self {
        Self { http }
    }

    /// The address of the search for `name`.
    pub fn search_url(name: &str) -> String {
        format!(
            "{}?q={}&fq={}&rows={}&wt=json&fl={}",
            cfg::NINTENDO_EU_SEARCH,
            encode_query(&search_term(name)),
            encode_query("type:GAME"),
            cfg::NINTENDO_EU_ROWS,
            FIELDS
        )
    }

    /// The games the store lists for `name`, best match first.
    pub fn search(&self, name: &str) -> Result<Vec<NintendoEntry>, MetaError> {
        if search_term(name).is_empty() {
            return Ok(Vec::new());
        }
        let response = self
            .http
            .get(&Self::search_url(name), &[("User-Agent", HTTP_USER_AGENT)])
            .map_err(|e| MetaError::Network(e.to_string()))?;
        if !response.is_success() {
            return Err(MetaError::Network(format!("status {}", response.status)));
        }
        parse_answer(&response.body)
    }

    /// Downloads art chosen from an entry; refuses an address outside Nintendo's media.
    pub fn download(&self, url: &str) -> Result<Vec<u8>, MetaError> {
        if !url.starts_with(cfg::NINTENDO_EU_MEDIA_PREFIX) {
            return Err(MetaError::Parse("image outside Nintendo's media".into()));
        }
        self.http
            .get_bytes(url, &[("User-Agent", HTTP_USER_AGENT)])
            .map_err(|e| MetaError::Network(e.to_string()))
    }
}
