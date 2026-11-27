//! Which HowLongToBeat entry a title is, with an "ambiguous" outcome, on top of the exact rule of
//! [`super::pick`].
//!
//! Exact spelling (name, alias or paired version, after normalisation) decides first, as
//! [`super::pick`] does; the entry on the game's platform wins, and two different entries on that
//! platform are ambiguous (two games both called "Doom" on the same console). When no entry is
//! spelled like the title, the most similar one is taken only if it is similar enough, has the
//! same numbers (a sequel is never the original), and is clearly ahead of the next one. A wrong
//! match is worse than none: ambiguous and absent both give no times.

use std::collections::HashMap;

use zl_config::hltb as cfg;
use zl_media::match_key;

use super::{is_game, names, on_platform, pick, to_info, HltbInfo, HltbItem};

/// The outcome of choosing among the site's results.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    /// This is the game.
    Found(HltbInfo),
    /// Several entries fit equally well: better none than the wrong one.
    Ambiguous,
    /// Nothing fits.
    NoMatch,
}

/// The entry of `items` that `title` is, preferring the one on `platform`.
pub fn choose(items: &[HltbItem], title: &str, platform: Option<&str>) -> Choice {
    let key = match_key(title);
    if key.is_empty() {
        return Choice::NoMatch;
    }
    if items.iter().any(|i| is_game(i, &key)) {
        return choose_exact(items, &key, title, platform);
    }
    choose_similar(items, &key, platform)
}

/// The choice when at least one entry is spelled like the title.
fn choose_exact(items: &[HltbItem], key: &str, title: &str, platform: Option<&str>) -> Choice {
    let on: Vec<&HltbItem> = items
        .iter()
        .filter(|i| is_game(i, key) && on_platform(i, platform))
        .collect();
    match on.as_slice() {
        [] => pick(items, title, platform).map_or(Choice::NoMatch, Choice::Found),
        [one] => Choice::Found(to_info(one)),
        _ => Choice::Ambiguous,
    }
}

/// The choice by similarity, when no entry is spelled like the title.
fn choose_similar(items: &[HltbItem], key: &str, platform: Option<&str>) -> Choice {
    let mut scored: Vec<(f64, &HltbItem)> = items
        .iter()
        .map(|i| (best_similarity(i, key), i))
        .filter(|(score, _)| *score >= cfg::HLTB_MIN_SIMILARITY)
        .collect();
    if scored.iter().any(|(_, i)| on_platform(i, platform)) {
        scored.retain(|(_, i)| on_platform(i, platform));
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    match scored.as_slice() {
        [] => Choice::NoMatch,
        [(_, only)] => Choice::Found(to_info(only)),
        [(best, first), (next, _), ..] if best - next >= cfg::HLTB_MIN_MARGIN => {
            Choice::Found(to_info(first))
        }
        _ => Choice::Ambiguous,
    }
}

/// How alike an entry is to the title key: the best of its names, 0 when its numbers differ.
fn best_similarity(item: &HltbItem, key: &str) -> f64 {
    names(&item.game_name, item.game_alias.as_deref())
        .iter()
        .map(|n| match_key(n))
        .filter(|other| numbers(other) == numbers(key))
        .map(|other| similarity(key, &other))
        .fold(0.0, f64::max)
}

/// The numbers of a key, roman ones read as digits (`ii` is `2`), in order: two titles with
/// different numbers are different games.
fn numbers(key: &str) -> Vec<String> {
    key.split_whitespace()
        .filter_map(|word| {
            if word.chars().any(|c| c.is_ascii_digit()) {
                return Some(word.to_string());
            }
            ROMAN
                .iter()
                .find(|(roman, _)| *roman == word)
                .map(|(_, n)| n.to_string())
        })
        .collect()
}

/// Roman numerals from 2 to 20 with their value (the lone `i`, `v` and `x` are too often just
/// letters, as in "Mega Man X").
const ROMAN: [(&str, u32); 16] = [
    ("ii", 2),
    ("iii", 3),
    ("iv", 4),
    ("vi", 6),
    ("vii", 7),
    ("viii", 8),
    ("ix", 9),
    ("xi", 11),
    ("xii", 12),
    ("xiii", 13),
    ("xiv", 14),
    ("xv", 15),
    ("xvi", 16),
    ("xvii", 17),
    ("xviii", 18),
    ("xix", 19),
];

/// Overlap of the letter pairs of two keys, from 0 (nothing shared) to 1 (the same letters in
/// the same pairs), spaces ignored.
fn similarity(a: &str, b: &str) -> f64 {
    let (pa, pb) = (pairs(a), pairs(b));
    let total: usize = pa.values().sum::<usize>() + pb.values().sum::<usize>();
    if total == 0 {
        return 0.0;
    }
    let shared: usize = pa
        .iter()
        .map(|(pair, n)| (*n).min(pb.get(pair).copied().unwrap_or(0)))
        .sum();
    (2 * shared) as f64 / total as f64
}

/// How many times each pair of neighbouring letters occurs in a key, spaces removed.
fn pairs(key: &str) -> HashMap<(char, char), usize> {
    let letters: Vec<char> = key.chars().filter(|c| !c.is_whitespace()).collect();
    let mut counts = HashMap::new();
    for pair in letters.windows(2) {
        *counts.entry((pair[0], pair[1])).or_insert(0) += 1;
    }
    counts
}
