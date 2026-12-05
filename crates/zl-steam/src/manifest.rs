//! The app manifests a Steam install keeps in its `steamapps` folder (`appmanifest_<id>.acf`):
//! one per game installed or being installed, in Valve's KeyValues text. A Steam client on
//! Android (DroidDeck) keeps the same folder, so reading it tells which games are installed there.
//!
//! The format, as far as these files go: quoted strings (with `\"` and `\\` escapes), `{` and
//! `}` for nested blocks, `//` comments to the end of the line. The top block is `"AppState"`.
//! Bit 4 of `StateFlags` means "fully installed"; other bits (2: an update is queued, 1024: an
//! update is running) do not stop a game from being installed.

/// File name prefix of an app manifest. A format fact of Steam.
const MANIFEST_PREFIX: &str = "appmanifest_";
/// File name suffix of an app manifest. A format fact of Steam.
const MANIFEST_SUFFIX: &str = ".acf";
/// The bit of `StateFlags` that says the game is fully installed. A format fact of Steam.
const STATE_FULLY_INSTALLED: u32 = 4;

/// A game a Steam library holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    /// Steam app id.
    pub app_id: u32,
    /// Name of the game (the install folder when the manifest has no name).
    pub name: String,
    /// Whether the game is fully installed (it may be downloading otherwise).
    pub installed: bool,
}

/// Whether `file_name` is the name of an app manifest: `appmanifest_<digits>.acf`.
pub fn is_manifest_name(file_name: &str) -> bool {
    file_name
        .strip_prefix(MANIFEST_PREFIX)
        .and_then(|rest| rest.strip_suffix(MANIFEST_SUFFIX))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

/// A token of KeyValues text.
#[derive(Debug, PartialEq, Eq)]
enum Token {
    /// A quoted or bare string.
    Text(String),
    /// `{`.
    Open,
    /// `}`.
    Close,
}

/// Reads a quoted string whose opening quote was consumed; `None` when it never closes.
fn quoted(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
}

/// The tokens of `text`; a string cut short ends the list.
fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '"' => match quoted(&mut chars) {
                Some(s) => out.push(Token::Text(s)),
                None => break,
            },
            '/' if chars.peek() == Some(&'/') => while chars.next_if(|&n| n != '\n').is_some() {},
            c if c.is_whitespace() => {}
            c => {
                let mut bare = String::from(c);
                while let Some(n) =
                    chars.next_if(|n| !n.is_whitespace() && !matches!(n, '{' | '}' | '"'))
                {
                    bare.push(n);
                }
                out.push(Token::Text(bare));
            }
        }
    }
    out
}

/// The plain `"key" "value"` pairs directly inside the first block of `text` (nested blocks are
/// skipped), in order.
fn top_pairs(text: &str) -> Vec<(String, String)> {
    let toks = tokens(text);
    let Some(start) = toks.iter().position(|t| *t == Token::Open) else {
        return Vec::new();
    };
    let mut pairs = Vec::new();
    let mut depth = 0usize;
    let mut i = start + 1;
    while i < toks.len() {
        match (&toks[i], toks.get(i + 1)) {
            (Token::Open, _) => depth += 1,
            (Token::Close, _) if depth == 0 => break,
            (Token::Close, _) => depth -= 1,
            (Token::Text(key), Some(Token::Text(value))) if depth == 0 => {
                pairs.push((key.clone(), value.clone()));
                i += 1;
            }
            (Token::Text(_), _) => {}
        }
        i += 1;
    }
    pairs
}

/// The game an app manifest describes; `None` when it has no valid app id.
pub fn parse_manifest(text: &str) -> Option<InstalledApp> {
    let pairs = top_pairs(text);
    let get = |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
            .filter(|v| !v.is_empty())
    };
    let app_id = get("appid")?.parse::<u32>().ok().filter(|id| *id > 0)?;
    let name = get("name").or_else(|| get("installdir"))?.to_owned();
    let flags = get("StateFlags")
        .and_then(|f| f.parse::<u32>().ok())
        .unwrap_or(0);
    Some(InstalledApp {
        app_id,
        name,
        installed: flags & STATE_FULLY_INSTALLED != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::{tokens, Token};

    /// Bare words, braces glued to text and comments are tokens the way Valve's reader sees them.
    #[test]
    fn bare_words_braces_and_comments() {
        let toks = tokens("a{\"b\" c}// x { y\n\"d\"");
        assert_eq!(
            toks,
            vec![
                Token::Text("a".into()),
                Token::Open,
                Token::Text("b".into()),
                Token::Text("c".into()),
                Token::Close,
                Token::Text("d".into()),
            ]
        );
    }
}
