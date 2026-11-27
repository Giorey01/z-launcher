//! Parser for the clrmamepro-style `.dat` text files of libretro-database.
//!
//! A file is a list of blocks, `name ( key value key value ... )`, where a value is a quoted
//! string (with `\"` and `\\` escapes) or a bare word, and a value can itself be a block
//! (`rom ( ... )`). The first block, `clrmamepro`, describes the file; every `game` block is one
//! game with its `rom` entries. Digests are returned in lower case. Blocks and keys this module
//! does not know are skipped, so a newer file still reads.

use std::fmt;
use std::iter::Peekable;
use std::vec::IntoIter;

/// Why a file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatError {
    /// A quoted string is never closed.
    UnterminatedString {
        /// Line where the string starts (1-based).
        line: usize,
    },
    /// A `)` with no `(`, or a `(` never closed.
    Unbalanced {
        /// Line of the stray or unclosed parenthesis (1-based).
        line: usize,
    },
    /// A key with no value, or text outside a block.
    Unexpected {
        /// Line of the offending token (1-based).
        line: usize,
    },
}

impl DatError {
    /// A stable code for the error, never a sentence.
    pub fn code(self) -> &'static str {
        match self {
            DatError::UnterminatedString { .. } => "dat_unterminated_string",
            DatError::Unbalanced { .. } => "dat_unbalanced",
            DatError::Unexpected { .. } => "dat_unexpected",
        }
    }
}

impl fmt::Display for DatError {
    /// The code and the line, for logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (DatError::UnterminatedString { line }
        | DatError::Unbalanced { line }
        | DatError::Unexpected { line }) = *self;
        write!(f, "{} at line {line}", self.code())
    }
}

/// One `rom ( ... )` entry of a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatRom {
    /// File name.
    pub name: String,
    /// Size in bytes, when written.
    pub size: Option<u64>,
    /// CRC32, 8 lower-case hex digits.
    pub crc: Option<String>,
    /// MD5, 32 lower-case hex digits.
    pub md5: Option<String>,
    /// SHA1, 40 lower-case hex digits.
    pub sha1: Option<String>,
    /// Serial written on the rom entry.
    pub serial: Option<String>,
}

/// One `game ( ... )` block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatGame {
    /// The `key value` pairs of the game itself (`name`, `description`, `genre`, ...), keys in
    /// lower case, in file order. A key can repeat.
    pub fields: Vec<(String, String)>,
    /// Its `rom` entries.
    pub roms: Vec<DatRom>,
}

impl DatGame {
    /// The first value of `key` (lower case), if the game has it.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// A whole file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dat {
    /// The pairs of the `clrmamepro` header block (`name`, `version`, ...).
    pub header: Vec<(String, String)>,
    /// The games.
    pub games: Vec<DatGame>,
}

/// A piece of text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    /// `(`.
    Open,
    /// `)`.
    Close,
    /// A word or a quoted string.
    Word(String),
}

/// A token and the line it starts on.
type Spanned = (Token, usize);

/// Reads a quoted string whose opening quote was consumed; `line` moves past embedded newlines.
fn quoted(chars: &mut Peekable<std::str::Chars<'_>>, line: &mut usize) -> Result<String, DatError> {
    let start = *line;
    let mut word = String::new();
    loop {
        match chars.next() {
            None => return Err(DatError::UnterminatedString { line: start }),
            Some('"') => return Ok(word),
            Some('\\') if matches!(chars.peek(), Some('"' | '\\')) => word.extend(chars.next()),
            Some(ch) => {
                *line += usize::from(ch == '\n');
                word.push(ch);
            }
        }
    }
}

/// Splits `text` into tokens.
fn tokenize(text: &str) -> Result<Vec<Spanned>, DatError> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    let mut line = 1;
    while let Some(&c) = chars.peek() {
        match c {
            '\n' => line += 1,
            '(' | ')' => {
                tokens.push((if c == '(' { Token::Open } else { Token::Close }, line));
            }
            '"' => {
                chars.next();
                let start = line;
                tokens.push((Token::Word(quoted(&mut chars, &mut line)?), start));
                continue;
            }
            c if c.is_whitespace() => {}
            _ => {
                let mut word = String::new();
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || matches!(ch, '(' | ')' | '"') {
                        break;
                    }
                    word.push(ch);
                    chars.next();
                }
                tokens.push((Token::Word(word), line));
                continue;
            }
        }
        chars.next();
    }
    Ok(tokens)
}

/// What a block holds.
#[derive(Debug)]
enum Item {
    /// `key value`.
    Pair(String, String),
    /// `key ( ... )`.
    Block(String, Vec<Item>),
}

/// Reads the items of a block whose `(` (on `open_line`) was just consumed, up to its `)`.
fn items(
    tokens: &mut Peekable<IntoIter<Spanned>>,
    open_line: usize,
) -> Result<Vec<Item>, DatError> {
    let mut out = Vec::new();
    loop {
        match tokens.next() {
            None => return Err(DatError::Unbalanced { line: open_line }),
            Some((Token::Close, _)) => return Ok(out),
            Some((Token::Open, line)) => return Err(DatError::Unexpected { line }),
            Some((Token::Word(key), line)) => match tokens.next() {
                Some((Token::Word(value), _)) => out.push(Item::Pair(key, value)),
                Some((Token::Open, open)) => out.push(Item::Block(key, items(tokens, open)?)),
                _ => return Err(DatError::Unexpected { line }),
            },
        }
    }
}

/// `value` lower-cased when it is `len` hex digits, else `None`.
fn hex_digits(value: &str, len: usize) -> Option<String> {
    let ok = value.len() == len && value.chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| value.to_ascii_lowercase())
}

/// A `rom` block as a [`DatRom`]; a digest of the wrong length is left out.
fn rom_of(items: &[Item]) -> DatRom {
    let mut rom = DatRom::default();
    for item in items {
        let Item::Pair(key, value) = item else {
            continue;
        };
        match key.to_ascii_lowercase().as_str() {
            "name" => rom.name.clone_from(value),
            "size" => rom.size = value.parse().ok(),
            "crc" => rom.crc = hex_digits(value, 8),
            "md5" => rom.md5 = hex_digits(value, 32),
            "sha1" => rom.sha1 = hex_digits(value, 40),
            "serial" => rom.serial = Some(value.clone()),
            _ => {}
        }
    }
    rom
}

/// A `game` block as a [`DatGame`].
fn game_of(items: Vec<Item>) -> DatGame {
    let mut game = DatGame::default();
    for item in items {
        match item {
            Item::Pair(key, value) => game.fields.push((key.to_ascii_lowercase(), value)),
            Item::Block(key, inner) if key.eq_ignore_ascii_case("rom") => {
                game.roms.push(rom_of(&inner));
            }
            Item::Block(..) => {}
        }
    }
    game
}

/// The pair of an item, `None` for a block.
fn pair_of(item: Item) -> Option<(String, String)> {
    match item {
        Item::Pair(key, value) => Some((key.to_ascii_lowercase(), value)),
        Item::Block(..) => None,
    }
}

/// Reads one `.dat` file.
pub fn parse_dat(text: &str) -> Result<Dat, DatError> {
    let mut tokens = tokenize(text.trim_start_matches('\u{feff}'))?
        .into_iter()
        .peekable();
    let mut dat = Dat::default();
    while let Some((token, line)) = tokens.next() {
        let Token::Word(name) = token else {
            return Err(DatError::Unbalanced { line });
        };
        let Some((Token::Open, open)) = tokens.next() else {
            return Err(DatError::Unexpected { line });
        };
        let body = items(&mut tokens, open)?;
        match name.to_ascii_lowercase().as_str() {
            "clrmamepro" => dat.header.extend(body.into_iter().filter_map(pair_of)),
            "game" | "machine" | "resource" => dat.games.push(game_of(body)),
            _ => {}
        }
    }
    Ok(dat)
}

impl std::error::Error for DatError {}
