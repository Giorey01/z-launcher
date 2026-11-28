//! Matching a game's name to the name a catalogue lists it under: the exact comparable form
//! first, then the longest listed name that is the start of the title (or the other way round) up
//! to a word boundary, as long as the extra words are a subtitle or a release tag and not another
//! game ("Resident Evil" never takes "Resident Evil 2").
//!
//! The cases are table-driven from `fixtures/titledb/match-rules.json`.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use zl_config::switch::MATCH_MIN_PREFIX_LEN;
use zl_media::normalize;

/// Places and countries a release tag can name, as they read once normalised. Multi-word ones
/// are matched as a phrase.
const PLACES: &[&str] = &[
    "europe",
    "eur",
    "eu",
    "pal",
    "uk",
    "united kingdom",
    "england",
    "ireland",
    "australia",
    "aus",
    "au",
    "new zealand",
    "germany",
    "austria",
    "france",
    "spain",
    "italy",
    "netherlands",
    "holland",
    "belgium",
    "switzerland",
    "scandinavia",
    "nordic",
    "sweden",
    "denmark",
    "norway",
    "finland",
    "greece",
    "portugal",
    "poland",
    "russia",
    "rus",
    "czech republic",
    "croatia",
    "hungary",
    "turkey",
    "usa",
    "us",
    "ntsc u",
    "ntsc us",
    "ntsc",
    "canada",
    "latin america",
    "mexico",
    "japan",
    "jp",
    "jpn",
    "ntsc j",
    "korea",
    "kr",
    "kor",
    "china",
    "taiwan",
    "hong kong",
    "tw",
    "hk",
    "asia",
    "brazil",
    "br",
    "world",
    "ue",
];

/// Words that tag a release rather than name a game, besides the places: test builds,
/// "unlicensed".
const TAIL_WORDS: &[&str] = &[
    "beta",
    "proto",
    "prototype",
    "demo",
    "sample",
    "unl",
    "unlicensed",
    "rev",
    "revision",
    "ntsc",
    "pal",
    "shindou",
    "edition",
];

/// Roman numerals that number a sequel.
const SEQUEL_NUMERALS: &[&str] = &["ii", "iii", "iv", "vi", "vii", "viii", "ix", "xi", "xii"];

/// Compiles a static pattern known to be valid at development time.
fn compile(pattern: &str) -> Regex {
    match Regex::new(pattern) {
        Ok(re) => re,
        Err(_) => unreachable!("static pattern is valid"),
    }
}

/// A word that names a disc of the same game (`disc`, `cd2`, `disk0`).
static DISC_WORD: LazyLock<Regex> = LazyLock::new(|| compile(r"^(?:disc|disk|cd|dvd|umd)\d*$"));

/// A version word (`v2`).
static VERSION_WORD: LazyLock<Regex> = LazyLock::new(|| compile(r"^v\d+$"));

/// The separators between the parts of a title: a spaced dash, a colon, an underscore for a colon.
static SUBTITLE_SPLIT: LazyLock<Regex> =
    LazyLock::new(|| compile("\\s[-\u{2012}-\u{2015}]\\s|:\\s|\u{1}"));

/// A word character followed by an underscore and a space (a colon written as an underscore).
static UNDERSCORE_COLON: LazyLock<Regex> = LazyLock::new(|| compile(r"(\w)_\s"));

/// Whether `word` is a number of one or two digits.
fn is_short_number(word: &str) -> bool {
    (1..=2).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_digit())
}

/// Whether the words a longer title adds to a shorter one start another game, not a subtitle:
/// "and bruised", a sequel number ("2", "ii"). A year ("2003") is not a sequel.
pub fn starts_other_game(rest: &str) -> bool {
    let first = rest.split_whitespace().next().unwrap_or_default();
    first == "and" || is_short_number(first) || SEQUEL_NUMERALS.contains(&first)
}

/// Whether the normalised words are only a release tag: places, a lone letter, test and version
/// tags, disc numbers. A number or any other word makes them part of the title.
pub fn is_release_tail(rest: &str) -> bool {
    let mut text = rest.to_string();
    for place in PLACES.iter().filter(|p| p.contains(' ')) {
        text = text.replace(place, &place.replace(' ', "_"));
    }
    let (mut after_version, mut after_disc) = (false, false);
    for word in text.split(' ') {
        let numeric = word.bytes().all(|b| b.is_ascii_digit()) && !word.is_empty();
        if DISC_WORD.is_match(word) {
            after_disc = true;
        } else if after_disc && (numeric || word == "of") {
            continue;
        } else if VERSION_WORD.is_match(word) || word == "rev" || word == "revision" {
            after_version = true;
        } else if after_version && numeric {
            continue;
        } else if is_tag_word(word) {
            after_version = false;
        } else {
            return false;
        }
    }
    true
}

/// Whether one word is a release tag on its own.
fn is_tag_word(word: &str) -> bool {
    let place = word.replace('_', " ");
    TAIL_WORDS.contains(&word)
        || (word.len() == 1 && word.bytes().all(|b| b.is_ascii_lowercase()))
        || PLACES.contains(&place.as_str())
}

/// The title as normalised parts joined by ` | ` at its subtitle separators, so "Wave Race 64 -
/// Kawasaki Jet Ski" (a subtitle) differs from "Resident Evil 2" (another game).
pub fn subtitle_form(title: &str) -> String {
    let marked = UNDERSCORE_COLON.replace_all(title, "$1\u{1} ");
    SUBTITLE_SPLIT
        .split(&marked)
        .map(normalize)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// How a [`Matcher`] joins names.
#[derive(Debug, Clone, Copy, Default)]
pub struct MatcherOptions {
    /// A prefix joins only where the extra words open a subtitle, never a sequel or another game.
    pub subtitle_only: bool,
    /// No prefix joins at all: only names equal once normalised match.
    pub exact: bool,
    /// Apostrophes are dropped before comparing ("Yoshis" meets "Yoshi's").
    pub fold_apostrophes: bool,
}

/// Items indexed by the comparable form of their name.
pub struct Matcher<T> {
    /// The item of each key.
    by_key: HashMap<String, T>,
    /// The folded name each key came from, for the subtitle form.
    raw_by_key: HashMap<String, String>,
    /// The keys long enough for a prefix join, longest first.
    keys: Vec<String>,
    /// How names join.
    options: MatcherOptions,
}

impl MatcherOptions {
    /// The name as the matcher compares it.
    fn fold(self, name: &str) -> String {
        if self.fold_apostrophes {
            name.replace(['\'', '\u{2019}'], "")
        } else {
            name.to_string()
        }
    }
}

impl<T> Matcher<T> {
    /// Indexes `items` (name, item). When two names have the same key, `better(new, old)` says
    /// whether the new item replaces the old one.
    pub fn new(
        items: impl IntoIterator<Item = (String, T)>,
        better: impl Fn(&T, &T) -> bool,
        options: MatcherOptions,
    ) -> Matcher<T> {
        let mut by_key: HashMap<String, T> = HashMap::new();
        let mut raw_by_key: HashMap<String, String> = HashMap::new();
        for (name, item) in items {
            let raw = options.fold(&name);
            let key = normalize(&raw);
            if key.is_empty() {
                continue;
            }
            match by_key.get(&key) {
                Some(old) if !better(&item, old) => {}
                _ => {
                    by_key.insert(key.clone(), item);
                }
            }
            raw_by_key.entry(key).or_insert(raw);
        }
        let mut keys: Vec<String> = by_key
            .keys()
            .filter(|k| k.chars().count() >= MATCH_MIN_PREFIX_LEN)
            .cloned()
            .collect();
        keys.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        Matcher {
            by_key,
            raw_by_key,
            keys,
            options,
        }
    }

    /// Number of distinct keys.
    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    /// Whether nothing is indexed.
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    /// Whether the words `key` and `name` differ by are a subtitle or a release tag.
    fn subtitle_join(&self, name: &str, folded: &str, key: &str) -> bool {
        let n_form = subtitle_form(folded);
        let raw = self.raw_by_key.get(key).map_or(key, String::as_str);
        let k_form = subtitle_form(raw);
        if n_form.starts_with(&format!("{k_form} | "))
            || k_form.starts_with(&format!("{n_form} | "))
        {
            return true;
        }
        let tail_of = |long: &str, short: &str| {
            long.strip_prefix(short)
                .and_then(|r| r.strip_prefix(' '))
                .is_some_and(is_release_tail)
        };
        tail_of(name, key) || tail_of(key, name)
    }

    /// Whether `key` joins `name` by a word prefix.
    fn prefix_join(&self, name: &str, folded: &str, key: &str) -> bool {
        let name_longer = name.strip_prefix(key).and_then(|r| r.strip_prefix(' '));
        let key_longer = key.strip_prefix(name).and_then(|r| r.strip_prefix(' '));
        let Some(rest) = name_longer.or(key_longer) else {
            return false;
        };
        if self.subtitle_join(name, folded, key) {
            return true;
        }
        !self.options.subtitle_only && !starts_other_game(rest)
    }

    /// The item listed under `name`: the exact key, else the longest key that is a word prefix of
    /// the name or the other way round, under the rules of the module.
    pub fn find(&self, name: &str) -> Option<&T> {
        let folded = self.options.fold(name);
        let key = normalize(&folded);
        if key.is_empty() {
            return None;
        }
        if let Some(item) = self.by_key.get(&key) {
            return Some(item);
        }
        if self.options.exact {
            return None;
        }
        let joined = self
            .keys
            .iter()
            .find(|k| self.prefix_join(&key, &folded, k))?;
        self.by_key.get(joined)
    }
}
