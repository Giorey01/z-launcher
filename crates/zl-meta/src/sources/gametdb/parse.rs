//! A streaming reader of a GameTDB XML dump: one [`GameTdbEntry`] at a time, so a 40 MB file
//! never sits in memory.
//!
//! The facts of the format, shared by the five dumps: `<game name="...">` holds `<id>`,
//! `<locale lang="XX">` with `<title>` and `<synopsis>`, `<developer>`, `<publisher>`,
//! `<date year month day>` (any part may be empty), `<genre>` as a comma list, and
//! `<input players...>` whose attributes (`players`, `players-multi-cart`...) count the players.
//! Outside `<game>` the files hold company and genre tables, which are skipped.

use std::io::BufRead;

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use super::entry::GameTdbEntry;
use crate::error::MetaError;

/// The text element being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// `<id>`.
    Id,
    /// `<title>` of a locale.
    Title,
    /// `<synopsis>` of a locale.
    Synopsis,
    /// `<developer>`.
    Developer,
    /// `<publisher>`.
    Publisher,
    /// `<genre>`.
    Genre,
}

/// The slot of an element name, `None` for the elements that are not read as text.
fn slot_of(name: &[u8]) -> Option<Slot> {
    match name {
        b"id" => Some(Slot::Id),
        b"title" => Some(Slot::Title),
        b"synopsis" => Some(Slot::Synopsis),
        b"developer" => Some(Slot::Developer),
        b"publisher" => Some(Slot::Publisher),
        b"genre" => Some(Slot::Genre),
        _ => None,
    }
}

/// The unescaped value of the attribute `key`, if present.
fn attr(e: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    let found = e.attributes().flatten().find(|a| a.key.as_ref() == key)?;
    Some(found.unescape_value().ok()?.into_owned())
}

/// The game being read.
#[derive(Default)]
struct Builder {
    /// The entry so far.
    entry: GameTdbEntry,
    /// Inside a `<game>`.
    open: bool,
    /// The language of the `<locale>` being read.
    lang: Option<String>,
    /// The element whose text is being read.
    slot: Option<Slot>,
    /// The text read so far for the slot.
    text: String,
    /// The `<input>` element was seen (only the first counts).
    input_seen: bool,
}

impl Builder {
    /// An element opens (or is empty).
    fn start(&mut self, e: &BytesStart<'_>) {
        let name = e.name();
        match name.as_ref() {
            b"game" => {
                *self = Builder {
                    open: true,
                    ..Builder::default()
                }
            }
            _ if !self.open => {}
            b"locale" => self.lang = attr(e, b"lang").map(|l| l.to_ascii_uppercase()),
            b"date" => self.date(e),
            b"input" => self.input(e),
            other => {
                self.slot = slot_of(other);
                self.text.clear();
            }
        }
    }

    /// `<date year month day>`: each part may be empty.
    fn date(&mut self, e: &BytesStart<'_>) {
        let number = |key: &[u8]| attr(e, key).and_then(|v| v.trim().parse::<u16>().ok());
        self.entry.year = number(b"year").filter(|y| *y > 0);
        self.entry.month = number(b"month")
            .filter(|m| (1..=12).contains(m))
            .and_then(|m| u8::try_from(m).ok());
        self.entry.day = number(b"day")
            .filter(|d| (1..=31).contains(d))
            .and_then(|d| u8::try_from(d).ok());
    }

    /// `<input players...>`: the greatest of the player counts.
    fn input(&mut self, e: &BytesStart<'_>) {
        if self.input_seen {
            return;
        }
        self.input_seen = true;
        let most = e
            .attributes()
            .flatten()
            .filter(|a| a.key.as_ref().starts_with(b"players"))
            .filter_map(|a| a.unescape_value().ok()?.trim().parse::<u8>().ok())
            .max();
        self.entry.players = most.filter(|p| *p > 0);
    }

    /// Text inside the open element.
    fn text(&mut self, piece: &str) {
        if self.slot.is_some() {
            self.text.push_str(piece);
        }
    }

    /// An element closes. Returns the entry when it was the `<game>`.
    fn end(&mut self, name: &[u8]) -> Option<GameTdbEntry> {
        if name == b"game" && self.open {
            self.open = false;
            return Some(std::mem::take(&mut self.entry));
        }
        if name == b"locale" {
            self.lang = None;
        }
        if let Some(slot) = self.slot.take() {
            let value = self.text.trim().to_string();
            self.text.clear();
            self.store(slot, value);
        }
        None
    }

    /// Puts the text of a slot into the entry.
    fn store(&mut self, slot: Slot, value: String) {
        if value.is_empty() {
            return;
        }
        let lang = self.lang.clone();
        match (slot, lang) {
            (Slot::Id, _) => self.entry.id = value,
            (Slot::Title, Some(l)) => {
                self.entry.titles.insert(l, value);
            }
            (Slot::Synopsis, Some(l)) => {
                self.entry.synopses.insert(l, value);
            }
            (Slot::Developer, _) => self.entry.developer = Some(value),
            (Slot::Publisher, _) => self.entry.publisher = Some(value),
            (Slot::Genre, _) => self.entry.genres = genres_of(&value),
            _ => {}
        }
    }
}

/// The genres of a comma list, lower case, without the `demo` marker.
fn genres_of(list: &str) -> Vec<String> {
    list.split(',')
        .map(|g| g.trim().to_lowercase())
        .filter(|g| !g.is_empty() && g != "demo")
        .collect()
}

/// Reads every game of a dump and hands it to `on_entry`; the count of games that have an id
/// and a title. A file that is not XML, or that holds no game at all, is an error.
pub fn parse_dump<R: BufRead>(
    source: R,
    on_entry: &mut dyn FnMut(GameTdbEntry) -> Result<(), MetaError>,
) -> Result<u32, MetaError> {
    let mut reader = Reader::from_reader(source);
    let mut builder = Builder::default();
    let mut buf = Vec::new();
    let mut count = 0;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => builder.start(&e),
            Ok(Event::Empty(e)) => {
                builder.start(&e);
                builder.end(e.name().as_ref());
            }
            Ok(Event::Text(t)) => builder.text(&t.unescape().unwrap_or_default()),
            Ok(Event::CData(t)) => builder.text(&String::from_utf8_lossy(&t)),
            Ok(Event::End(e)) => {
                if let Some(entry) = builder.end(e.name().as_ref()) {
                    if !entry.id.is_empty() && !entry.titles.is_empty() {
                        on_entry(entry)?;
                        count += 1;
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(MetaError::Parse(format!("xml {e}"))),
        }
        buf.clear();
    }
    if count == 0 {
        return Err(MetaError::Parse("empty".into()));
    }
    Ok(count)
}
