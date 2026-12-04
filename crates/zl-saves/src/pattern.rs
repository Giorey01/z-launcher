//! The patterns of a save location (`docs/spec/saves.md` §2): `*`, `?` and `**` segments, with
//! `{variables}` that enter as literal text, compared ignoring ASCII case.

/// The values a game gives to the variables of a pattern.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameKey {
    /// File name of the game without its last extension.
    pub stem: String,
    /// The id the emulator knows the game by, when known.
    pub title_id: Option<String>,
    /// Platform id of the game.
    pub platform: String,
}

/// One piece of a segment.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    /// A character that must be there (lower case).
    Lit(char),
    /// Any run of characters, also none.
    Any,
    /// Exactly one character.
    One,
}

/// A segment of a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seg {
    /// `**`: zero or more folders.
    Deep,
    /// A name with wildcards.
    Name(Vec<Tok>),
}

/// A compiled pattern over relative paths with `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// Its segments.
    segs: Vec<Seg>,
}

/// Hex digits in each half of a 16-digit title id.
const ID_HALF: usize = 8;

/// The value of a game variable; `None` when the game has none.
fn value<'a>(name: &str, key: Option<&'a GameKey>) -> Option<&'a str> {
    let key = key?;
    match name {
        "stem" => Some(key.stem.as_str()).filter(|s| !s.is_empty()),
        "title_id" => key.title_id.as_deref().filter(|s| !s.is_empty()),
        "platform" => Some(key.platform.as_str()).filter(|s| !s.is_empty()),
        // The two halves of a 16-digit title id, as the 3DS file system splits its folders.
        "title_high" => value("title_id", Some(key)).and_then(|id| id.get(..ID_HALF)),
        "title_low" => value("title_id", Some(key))
            .filter(|id| id.len() == 2 * ID_HALF)
            .and_then(|id| id.get(ID_HALF..)),
        _ => None,
    }
}

/// Appends the tokens of one template segment: literal text, wildcards and variable values. A
/// variable without a value makes the whole pattern not applicable (`None`).
fn tokens(seg: &str, key: Option<&GameKey>) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let mut rest = seg;
    while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix('{') {
            let end = inner.find('}')?;
            out.extend(value(&inner[..end], key)?.chars().map(lit));
            rest = &inner[end + 1..];
            continue;
        }
        let mut chars = rest.chars();
        let c = chars.next()?;
        out.push(match c {
            '*' => Tok::Any,
            '?' => Tok::One,
            other => lit(other),
        });
        rest = chars.as_str();
    }
    Some(out)
}

/// A literal character, folded to lower case.
fn lit(c: char) -> Tok {
    Tok::Lit(c.to_ascii_lowercase())
}

impl Pattern {
    /// Compiles `template`; `None` when a variable has no value for `key` (the pattern does not
    /// apply to this game). Text inside a variable value is never a wildcard.
    pub fn compile(template: &str, key: Option<&GameKey>) -> Option<Pattern> {
        let mut segs = Vec::new();
        for part in template.split('/') {
            if part == "**" {
                segs.push(Seg::Deep);
            } else {
                segs.push(Seg::Name(tokens(part, key)?));
            }
        }
        Some(Pattern { segs })
    }

    /// Whether the relative path `path` (segments separated by `/`) matches.
    pub fn matches(&self, path: &str) -> bool {
        let parts: Vec<&str> = path.split('/').collect();
        match_segs(&self.segs, &parts)
    }
}

/// Matches segments against path parts.
fn match_segs(segs: &[Seg], parts: &[&str]) -> bool {
    match segs.split_first() {
        None => parts.is_empty(),
        Some((Seg::Deep, rest)) => (0..=parts.len()).any(|skip| match_segs(rest, &parts[skip..])),
        Some((Seg::Name(toks), rest)) => parts
            .split_first()
            .is_some_and(|(first, tail)| match_name(toks, first) && match_segs(rest, tail)),
    }
}

/// Matches one name against the tokens of a segment.
fn match_name(toks: &[Tok], name: &str) -> bool {
    let chars: Vec<char> = name.chars().map(|c| c.to_ascii_lowercase()).collect();
    let (mut t, mut c) = (0, 0);
    let mut backtrack: Option<(usize, usize)> = None;
    while c < chars.len() {
        match toks.get(t) {
            Some(Tok::Any) => {
                backtrack = Some((t, c));
                t += 1;
            }
            Some(Tok::One) => {
                t += 1;
                c += 1;
            }
            Some(Tok::Lit(l)) if *l == chars[c] => {
                t += 1;
                c += 1;
            }
            _ => match backtrack {
                Some((bt, bc)) => {
                    backtrack = Some((bt, bc + 1));
                    t = bt + 1;
                    c = bc + 1;
                }
                None => return false,
            },
        }
    }
    toks[t..].iter().all(|tok| *tok == Tok::Any)
}

/// The text of a template with its variables replaced by their values and no wildcard handling,
/// for folders (`dir`, bases); `None` when a variable has no value.
pub fn expand_plain(template: &str, key: Option<&GameKey>) -> Option<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let inner = &rest[open + 1..];
        let end = inner.find('}')?;
        out.push_str(value(&inner[..end], key)?);
        rest = &inner[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key with a stem that is full of characters that mean something to a glob.
    fn key(stem: &str) -> GameKey {
        GameKey {
            stem: stem.into(),
            title_id: Some("0100ABCD".into()),
            platform: "snes".into(),
        }
    }

    /// Whether `template` applied to the game `stem` matches `path`.
    fn hit(template: &str, stem: &str, path: &str) -> bool {
        Pattern::compile(template, Some(&key(stem))).is_some_and(|p| p.matches(path))
    }

    #[test]
    fn wildcards_stay_inside_a_segment_and_deep_crosses_folders() {
        assert!(hit("*.srm", "x", "game.srm"));
        assert!(!hit("*.srm", "x", "sub/game.srm"));
        assert!(hit("**/*.srm", "x", "game.srm"));
        assert!(hit("**/*.srm", "x", "a/b/game.srm"));
        assert!(hit("a/**/c", "x", "a/c"));
        assert!(hit("a/**/c", "x", "a/b/b/c"));
        assert!(!hit("a/**/c", "x", "b/c"));
        assert!(hit("game?.sav", "x", "game1.sav"));
        assert!(!hit("game?.sav", "x", "game.sav"));
        assert!(hit("a*b*c", "x", "aXXbYYc"));
        assert!(!hit("a*b*c", "x", "aXXbYY"));
    }

    #[test]
    fn matching_ignores_ascii_case() {
        assert!(hit("{stem}.SRM", "Zelda", "zelda.srm"));
        assert!(hit("**/{stem}.srm", "ZELDA", "Sub/Zelda.SRM"));
    }

    #[test]
    fn variable_values_are_literal_text() {
        // A title with `*` or `?` must match itself only.
        assert!(hit("{stem}.srm", "Mega*Man", "Mega*Man.srm"));
        assert!(!hit("{stem}.srm", "Mega*Man", "MegaXXMan.srm"));
        assert!(!hit("{stem}.srm", "What?", "Whatx.srm"));
        assert!(hit("{stem}.srm", "What?", "What?.srm"));
    }

    #[test]
    fn a_missing_value_makes_the_pattern_not_apply() {
        let no_id = GameKey {
            title_id: None,
            ..key("g")
        };
        assert_eq!(Pattern::compile("**/{title_id}/**", Some(&no_id)), None);
        assert_eq!(Pattern::compile("{stem}", None), None);
        assert_eq!(
            Pattern::compile("**/*.sav", None).map(|p| p.matches("a/b.sav")),
            Some(true)
        );
        let empty = GameKey {
            stem: String::new(),
            ..key("")
        };
        assert_eq!(Pattern::compile("{stem}.sav", Some(&empty)), None);
    }

    #[test]
    fn the_folder_of_a_switch_save_is_found_at_any_depth() {
        let p = Pattern::compile("**/{title_id}/**", Some(&key("g")));
        let p = p.as_ref();
        assert!(p.is_some_and(|p| p.matches("0000/UID/0100abcd/main")));
        assert!(p.is_some_and(|p| p.matches("0100ABCD/a/b")));
        assert!(!p.is_some_and(|p| p.matches("0000/UID/0100abce/main")));
    }

    #[test]
    fn plain_expansion_fills_variables_or_gives_nothing() {
        let k = key("g");
        assert_eq!(
            expand_plain("a/{platform}/b", Some(&k)).as_deref(),
            Some("a/snes/b")
        );
        assert_eq!(expand_plain("saves", None).as_deref(), Some("saves"));
        assert_eq!(expand_plain("{stem}", None), None);
    }
}
