//! Choosing, among the images a folder lists, the one that is a game's.
//!
//! The names asked for are tried in order, each way before the next one looser:
//! 1. the file name the catalogue name gives (`naming`), also with `and` spelled `&`;
//! 2. the whole name, normalised (case, spacing and `_`, `&`, `:` do not count);
//! 3. the title without its tags, narrowed by the rules of `libretro::names` (disc, region,
//!    release marks); a title several images fit equally takes the best region, never none;
//! 4. the whole name without apostrophes on both sides (`Yoshis Story` is `Yoshi's Story`);
//! 5. a looser key that also drops `and`, `the`, `a`, `an` (`Ringling Bros. & Barnum` is
//!    `Ringling Bros. _ Barnum`), for keys of at least a few characters.
//!
//! A wrong region's box is better than none, so unlike the catalogue match nothing here gives
//! up on ambiguity. The cases are table-driven from `fixtures/libretro-thumbnails/choose.json`.

use std::collections::HashMap;

use zl_config::thumbnails as cfg;

use super::naming::{fix_ampersand, thumb_file_name};
use crate::sources::libretro::names::{
    choose, normalize, parse_name, region_rank, NameMatch, NameParts,
};

/// The images of one folder, searchable by game name.
#[derive(Debug, Default)]
pub struct ThumbIndex {
    /// The names, without `.png`.
    names: Vec<String>,
    /// Each name taken apart, parallel to `names`.
    parts: Vec<NameParts>,
    /// Position by the exact name.
    exact: HashMap<String, usize>,
    /// Position by the whole normalised name (the best region keeps it).
    full: HashMap<String, usize>,
    /// Positions by title without tags.
    by_base: HashMap<String, Vec<usize>>,
    /// Position by the normalised name without apostrophes.
    plain: HashMap<String, usize>,
    /// Position by the loose key.
    loose: HashMap<String, usize>,
}

/// The name without apostrophes, straight or curly.
fn without_apostrophes(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .collect()
}

/// The loose key of a name: `_` as a space, normalised, `and`, `the`, `a` and `an` dropped.
fn loose_key(name: &str) -> String {
    normalize(&name.replace('_', " "))
        .split(' ')
        .filter(|w| !matches!(*w, "and" | "the" | "a" | "an"))
        .collect::<Vec<_>>()
        .join(" ")
}

impl ThumbIndex {
    /// The index of the images `names` (without `.png`).
    pub fn build(names: &[String]) -> ThumbIndex {
        let mut index = ThumbIndex::default();
        for name in names {
            let at = index.names.len();
            let parts = parse_name(name);
            index.names.push(name.clone());
            index.exact.entry(name.clone()).or_insert(at);
            index
                .by_base
                .entry(parts.base.clone())
                .or_default()
                .push(at);
            index.parts.push(parts);
        }
        for (at, name) in names.iter().enumerate() {
            let loose = loose_key(name);
            index.keep_best_full(normalize(name), at);
            index.keep_best_plain(normalize(&without_apostrophes(name)), at);
            if loose.chars().count() >= cfg::THUMBNAILS_LOOSE_MIN_KEY {
                index.keep_best_loose(loose, at);
            }
        }
        index
    }

    /// Whether the image at `a` has a better region than the one at `b`.
    fn better(&self, a: usize, b: usize) -> bool {
        region_rank(&self.parts[a]) < region_rank(&self.parts[b])
    }

    /// Records `at` under `key` in the whole-name map unless a better image holds it.
    fn keep_best_full(&mut self, key: String, at: usize) {
        let held = self.full.get(&key).copied();
        if held.is_none_or(|h| self.better(at, h)) {
            self.full.insert(key, at);
        }
    }

    /// Records `at` under `key` in the apostrophe-less map unless a better image holds it.
    fn keep_best_plain(&mut self, key: String, at: usize) {
        let held = self.plain.get(&key).copied();
        if held.is_none_or(|h| self.better(at, h)) {
            self.plain.insert(key, at);
        }
    }

    /// Records `at` under `key` in the loose map unless a better image holds it.
    fn keep_best_loose(&mut self, key: String, at: usize) {
        let held = self.loose.get(&key).copied();
        if held.is_none_or(|h| self.better(at, h)) {
            self.loose.insert(key, at);
        }
    }

    /// How many images the index holds.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Whether the index holds no image.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// The exact file name of one of `names`, also with its `and` spelled `&`.
    fn find_exact(&self, names: &[String]) -> Option<usize> {
        names.iter().find_map(|n| {
            let spelled = thumb_file_name(&fix_ampersand(n));
            self.exact
                .get(&thumb_file_name(n))
                .or_else(|| self.exact.get(&spelled))
                .copied()
        })
    }

    /// The image of the title of `name` without its tags, narrowed by the rules of the catalogue
    /// match; of several that fit equally, the best region, then the first by name.
    fn find_by_base(&self, name: &str) -> Option<usize> {
        let file = parse_name(name);
        let positions = self
            .by_base
            .get(&file.base)
            .filter(|_| !file.base.is_empty())?;
        let candidates: Vec<(usize, &NameParts)> =
            positions.iter().map(|&i| (i, &self.parts[i])).collect();
        match choose(&file, &candidates) {
            NameMatch::Found(at) => Some(at),
            NameMatch::Ambiguous | NameMatch::NotFound => positions
                .iter()
                .copied()
                .min_by_key(|&i| (region_rank(&self.parts[i]), &self.names[i])),
        }
    }

    /// The name, without `.png`, of the image that is the game of one of `names` (best first),
    /// or `None` when no image fits.
    pub fn find(&self, names: &[String]) -> Option<&str> {
        let at = self
            .find_exact(names)
            .or_else(|| {
                names
                    .iter()
                    .find_map(|n| self.full.get(&normalize(n)).copied())
            })
            .or_else(|| names.iter().find_map(|n| self.find_by_base(n)))
            .or_else(|| {
                let key = |n: &String| normalize(&without_apostrophes(n));
                names.iter().find_map(|n| self.plain.get(&key(n)).copied())
            })
            .or_else(|| {
                names
                    .iter()
                    .find_map(|n| self.loose.get(&loose_key(n)).copied())
            })?;
        self.names.get(at).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use serde::Deserialize;

    use super::*;

    /// One row of `fixtures/libretro-thumbnails/choose.json`.
    #[derive(Deserialize)]
    struct Case {
        /// What the row checks.
        name: String,
        /// The names of the images the folder lists.
        listing: Vec<String>,
        /// The names asked for, best first.
        ask: Vec<String>,
        /// The image expected, `None` for no image.
        expect: Option<String>,
    }

    /// Every row of the table picks its image.
    #[test]
    fn choice_follows_the_table() -> Result<(), Box<dyn Error>> {
        let text = include_str!("../../../../../fixtures/libretro-thumbnails/choose.json");
        let cases: Vec<Case> = serde_json::from_str(text)?;
        assert!(cases.len() >= 12, "the table must stay thorough");
        for c in cases {
            let index = ThumbIndex::build(&c.listing);
            assert_eq!(index.find(&c.ask), c.expect.as_deref(), "{}", c.name);
        }
        Ok(())
    }

    /// An empty folder holds nothing and finds nothing.
    #[test]
    fn empty_index_finds_nothing() {
        let index = ThumbIndex::build(&[]);
        assert!(index.is_empty());
        assert_eq!(index.len(), 0);
        assert_eq!(index.find(&["Okami (USA)".to_string()]), None);
    }
}
