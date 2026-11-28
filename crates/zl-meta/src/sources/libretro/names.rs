//! Matching a game by its name, for the files whose digest the catalogue cannot know (a
//! compressed disc, an encrypted dump): the name of the file or folder is compared with the
//! `name` of the games of the platform's dat files.
//!
//! First the whole name, normalised (case, spacing, `&`/`and`, `-`/`:` and other punctuation
//! do not count). Then the base title, the name without its `(...)` and `[...]` tags, among the
//! catalogue entries that share it, narrowed in this order: the disc number, the regions the
//! file names (else the preference of `zl-config`), the unfinished-release marks, the other tags
//! (`Rev 1`). A choice that is still not single is [`NameMatch::Ambiguous`], never a guess.

use std::collections::BTreeSet;

use zl_config::libretro as cfg;

/// The answer of a name lookup. Codes, not sentences: see [`NameMatch::code`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameMatch<T> {
    /// One game.
    Found(T),
    /// Several games fit equally well, so none is taken.
    Ambiguous,
    /// No game has this name.
    NotFound,
}

impl<T> NameMatch<T> {
    /// A stable code for the outcome, never a sentence.
    pub fn code(&self) -> &'static str {
        match self {
            NameMatch::Found(_) => "name_found",
            NameMatch::Ambiguous => "name_ambiguous",
            NameMatch::NotFound => "name_not_found",
        }
    }
}

/// A name taken apart: the base title and what its tags say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameParts {
    /// The title without tags, normalised.
    pub base: String,
    /// Regions named, as the catalogue spells them.
    pub regions: BTreeSet<String>,
    /// Disc number from `(Disc N)`.
    pub disc: Option<u32>,
    /// Unfinished-release marks (`beta`, `proto`, `demo`, `sample`), lower case.
    pub marks: BTreeSet<String>,
    /// Every other tag (`rev 1`, `v1.1`), normalised; languages and `[...]` groups are left out.
    pub others: BTreeSet<String>,
}

/// The name in a comparable form: lower case, `&` as `and`, every character that is not a
/// letter, a digit or a bracket as a space, runs of spaces as one.
pub fn normalize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.to_lowercase().chars() {
        match c {
            '&' => out.push_str(" and "),
            '(' | ')' | '[' | ']' => {
                out.push(' ');
                out.push(c);
                out.push(' ');
            }
            c if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits `name` into its title (the text outside the groups) and its `(...)` groups; `[...]`
/// groups are dropped.
fn split_groups(name: &str) -> (String, Vec<String>) {
    let mut title = String::new();
    let mut groups = Vec::new();
    let mut depth = 0u32;
    let mut square = 0u32;
    let mut current = String::new();
    for c in name.chars() {
        match c {
            '[' => square += 1,
            ']' => square = square.saturating_sub(1),
            _ if square > 0 => {}
            '(' => {
                depth += 1;
                if depth > 1 {
                    current.push(c);
                }
            }
            ')' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    groups.push(std::mem::take(&mut current));
                } else {
                    current.push(c);
                }
            }
            _ if depth > 0 => current.push(c),
            _ => title.push(c),
        }
    }
    (title, groups)
}

/// The disc number of a group like `Disc 2` or `Disc 2 of 3`.
fn disc_of(group: &str) -> Option<u32> {
    let lower = group.trim().to_lowercase();
    let rest = lower.strip_prefix("disc")?.trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The catalogue spelling of `word` when it is a region.
fn region_of(word: &str) -> Option<&'static str> {
    let word = word.trim();
    cfg::NAME_REGIONS
        .iter()
        .copied()
        .find(|r| r.eq_ignore_ascii_case(word))
}

/// Whether `part` looks like a language code (`En`, `Ja`, `Zh-Hant`).
fn is_language(part: &str) -> bool {
    let head = part.trim().split('-').next().unwrap_or("");
    (2..=3).contains(&head.len())
        && head.chars().all(|c| c.is_ascii_alphabetic())
        && head.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

/// Takes `name` apart.
pub fn parse_name(name: &str) -> NameParts {
    let (title, groups) = split_groups(name);
    let mut parts = NameParts {
        base: normalize(&title),
        ..NameParts::default()
    };
    for group in &groups {
        let items: Vec<&str> = group.split(',').collect();
        if let Some(disc) = disc_of(group) {
            parts.disc = Some(disc);
        } else if items.iter().all(|i| region_of(i).is_some()) {
            let found = items.iter().filter_map(|i| region_of(i));
            parts.regions.extend(found.map(str::to_string));
        } else if !items.iter().all(|i| is_language(i)) {
            add_tag(&mut parts, group);
        }
    }
    parts
}

/// Files a tag that is none of region, language or disc: an unfinished-release mark or other.
fn add_tag(parts: &mut NameParts, group: &str) {
    let tag = normalize(group);
    let first = tag.split(' ').next().unwrap_or("");
    if cfg::NAME_PRERELEASE_WORDS.contains(&first) {
        parts.marks.insert(first.to_string());
    } else if !tag.is_empty() {
        parts.others.insert(tag);
    }
}

/// How well the regions of a candidate rank in the configured preference (lower is better).
pub fn region_rank(parts: &NameParts) -> usize {
    let order = cfg::NAME_REGION_PREFERENCE;
    parts
        .regions
        .iter()
        .filter_map(|r| order.iter().position(|p| p == r))
        .min()
        .unwrap_or(order.len())
}

/// Keeps the candidates `keep` accepts, unless that would leave none.
fn narrow(pool: Vec<&NameParts>, keep: impl Fn(&NameParts) -> bool) -> Vec<&NameParts> {
    let kept: Vec<&NameParts> = pool.iter().copied().filter(|p| keep(p)).collect();
    if kept.is_empty() {
        pool
    } else {
        kept
    }
}

/// Narrows by region: those the file names, else the best of the preference.
fn by_region<'a>(pool: Vec<&'a NameParts>, file: &NameParts) -> Vec<&'a NameParts> {
    let named = narrow(pool, |c| {
        file.regions.is_empty() || !c.regions.is_disjoint(&file.regions)
    });
    let best = named.iter().map(|c| region_rank(c)).min();
    named
        .into_iter()
        .filter(|c| Some(region_rank(c)) == best)
        .collect()
}

/// Narrows by the other tags: those equal to the file's, else the candidates with none.
fn by_tags<'a>(pool: Vec<&'a NameParts>, file: &NameParts) -> Vec<&'a NameParts> {
    let exact: Vec<&NameParts> = pool
        .iter()
        .copied()
        .filter(|c| c.others == file.others)
        .collect();
    if exact.is_empty() {
        narrow(pool, |c| c.others.is_empty())
    } else {
        exact
    }
}

/// Chooses among catalogue entries of the same base title (`candidates`, as positions with
/// their parts) the one `file` means, or says why none. A file with no disc tag cannot choose
/// among discs, so several discs left is ambiguous.
pub fn choose(file: &NameParts, candidates: &[(usize, &NameParts)]) -> NameMatch<usize> {
    let pool: Vec<&NameParts> = candidates.iter().map(|(_, p)| *p).collect();
    if pool.is_empty() {
        return NameMatch::NotFound;
    }
    let pool = narrow(pool, |c| c.disc == file.disc);
    let pool = by_region(pool, file);
    let pool = narrow(pool, |c| c.marks == file.marks);
    let pool = narrow(pool, |c| file.marks.is_empty() == c.marks.is_empty());
    let pool = by_tags(pool, file);
    let mut left = candidates
        .iter()
        .filter(|(_, p)| pool.iter().any(|q| std::ptr::eq(*q, *p)));
    match (left.next(), left.next()) {
        (Some((i, _)), None) => NameMatch::Found(*i),
        _ => NameMatch::Ambiguous,
    }
}
