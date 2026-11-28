//! How libretro-thumbnails names its files and where they are: pure functions, table-driven from
//! `fixtures/libretro-thumbnails/naming.json`.
//!
//! A thumbnail is `<base>/<system>/<kind folder>/<name>.png`, where `<name>` is the catalogue
//! name of the game with the characters the repository's README lists written as `_`.

use zl_config::thumbnails as cfg;

/// The file name (no extension) of the thumbnail of the game the catalogue calls `name`: each
/// character of [`cfg::FILE_NAME_REPLACED`] becomes `_`.
pub fn thumb_file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if cfg::FILE_NAME_REPLACED.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// Whether `c` is a character of a word (ASCII letters and digits, and `_`).
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Spells out `&` that some collections write as `and` inside a word, as a catalogue name has it
/// (`MandM's` is `M&M's`): the first word that is an upper-case letter, `and`, an upper-case
/// letter and then only upper-case letters. Other names come back unchanged.
pub fn fix_ampersand(name: &str) -> String {
    let mut word_start: Option<usize> = None;
    for (at, c) in name
        .char_indices()
        .chain(std::iter::once((name.len(), ' ')))
    {
        match (word_start, is_word(c)) {
            (None, true) => word_start = Some(at),
            (Some(from), false) => {
                if let Some(fixed) = fix_word(&name[from..at]) {
                    return format!("{}{}{}", &name[..from], fixed, &name[at..]);
                }
                word_start = None;
            }
            _ => {}
        }
    }
    name.to_string()
}

/// `word` with its `and` as `&` when it has the shape of [`fix_ampersand`].
fn fix_word(word: &str) -> Option<String> {
    let rest = word.strip_prefix(|c: char| c.is_ascii_uppercase())?;
    let rest = rest.strip_prefix("and")?;
    let tail = rest.strip_prefix(|c: char| c.is_ascii_uppercase())?;
    if !tail.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    Some(format!("{}&{rest}", &word[..1]))
}

/// `text` as a URL path segment: everything but letters, digits and `-_.~` as `%XX` of its UTF-8
/// bytes. Parentheses, quotes, `!` and `*` are encoded too, as the images are asked for by their
/// full names and some clients refuse them bare.
pub fn encode_segment(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The address of the folder of `system` and `kind_folder` (with the trailing slash).
pub fn folder_url(system: &str, kind_folder: &str) -> String {
    format!(
        "{}/{}/{}/",
        cfg::THUMBNAILS_BASE,
        encode_segment(system),
        kind_folder
    )
}

/// The address of the image of the game the catalogue calls `name`.
pub fn thumb_url(system: &str, kind_folder: &str, name: &str) -> String {
    let file = encode_segment(&thumb_file_name(name));
    format!("{}{file}.png", folder_url(system, kind_folder))
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use serde::Deserialize;

    use super::*;

    /// One row of `fixtures/libretro-thumbnails/naming.json`.
    #[derive(Deserialize)]
    struct Case {
        /// What the row checks.
        name: String,
        /// The catalogue name.
        input: String,
        /// The expected file name.
        file: String,
        /// The system folder.
        system: String,
        /// The expected address of the box art in `system`.
        url: String,
    }

    /// Every row of the table gives its file name and address.
    #[test]
    fn names_and_urls_follow_the_table() -> Result<(), Box<dyn Error>> {
        let text = include_str!("../../../../../fixtures/libretro-thumbnails/naming.json");
        let cases: Vec<Case> = serde_json::from_str(text)?;
        assert!(cases.len() >= 10, "the table must stay thorough");
        for c in cases {
            assert_eq!(thumb_file_name(&c.input), c.file, "{}", c.name);
            let url = thumb_url(&c.system, zl_config::thumbnails::KIND_BOXARTS, &c.input);
            assert_eq!(url, c.url, "{}", c.name);
        }
        Ok(())
    }

    /// `and` inside a word is `&` only for the shape of `MandM's`, and only once.
    #[test]
    fn ampersand_is_fixed_only_in_its_shape() {
        assert_eq!(
            fix_ampersand("MandM's - Break 'em (USA)"),
            "M&M's - Break 'em (USA)"
        );
        assert_eq!(fix_ampersand("RandRB (USA)"), "R&RB (USA)");
        assert_eq!(fix_ampersand("Sand Storm (USA)"), "Sand Storm (USA)");
        assert_eq!(fix_ampersand("Mandela (USA)"), "Mandela (USA)");
        assert_eq!(fix_ampersand("AandB CandD"), "A&B CandD");
        assert_eq!(fix_ampersand(""), "");
    }
}
