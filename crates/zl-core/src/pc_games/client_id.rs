//! The ids of the clients that give a game one: the `.gamenative` file we write for GameNative
//! (`scanned_folder_with_id`) and the id the user copies from GameHub (`manual_id`).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use zl_config::pc_games::MAX_CLIENT_ID_CHARS;

use super::PcError;

/// Name of the hidden file that holds a game's id in its folder (a format fact of GameNative).
pub(crate) const ID_FILE: &str = ".gamenative";

/// Key of the id in the JSON of [`ID_FILE`] (a format fact of GameNative).
const ID_KEY: &str = "appId";

/// The id a `.gamenative` text holds: `{"appId": N}` or, as an older GameNative wrote it, a bare
/// integer. Only a positive 32-bit integer counts: anything else is a malformed file.
pub(crate) fn parse_app_id(text: &str) -> Option<i32> {
    let value: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let number = match &value {
        serde_json::Value::Object(map) => map.get(ID_KEY)?.as_i64()?,
        other => other.as_i64()?,
    };
    i32::try_from(number).ok().filter(|n| *n > 0)
}

/// The id stored in the `.gamenative` file of `folder`, when there is a valid one.
pub(crate) fn read_app_id(folder: &Path) -> Option<i32> {
    parse_app_id(&fs::read_to_string(folder.join(ID_FILE)).ok()?)
}

/// The ids already taken by the other game folders directly inside `storage` (`folder` itself
/// and folders with no valid `.gamenative` do not count).
pub(crate) fn ids_beside(storage: &Path, folder: &Path) -> HashSet<i32> {
    let Ok(entries) = fs::read_dir(storage) else {
        return HashSet::new();
    };
    entries
        .flatten()
        .filter(|e| e.path() != folder && e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| read_app_id(&e.path()))
        .collect()
}

/// The first id for a folder called `name`: a 32-bit FNV-1a hash of the name, cut to 31 bits so
/// it is a positive `i32` (never 0). The same name always gives the same first choice, so adding
/// the same game again does not produce a different id.
pub(crate) fn seed_id(name: &str) -> i32 {
    let hash = name.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    i32::try_from(hash & 0x7fff_ffff)
        .ok()
        .filter(|n| *n > 0)
        .unwrap_or(1)
}

/// The id after `id`: the next number, back to 1 after the largest `i32`.
fn next_id(id: i32) -> i32 {
    if id == i32::MAX {
        1
    } else {
        id + 1
    }
}

/// The id for a folder called `name` that is not in `used`: the seed, then the next numbers.
pub(crate) fn pick_id(name: &str, used: &HashSet<i32>) -> i32 {
    let mut id = seed_id(name);
    while used.contains(&id) {
        id = next_id(id);
    }
    id
}

/// The id of the game folder `folder` for GameNative: the one its `.gamenative` already holds,
/// unless another folder of `storage` or `taken` (the ids of our other GameNative games, whose
/// folders the client may have moved away) has it; else a new one, written to `.gamenative`. A
/// malformed file is replaced. `StorageUnreachable` when the file cannot be written.
pub(crate) fn ensure_app_id(
    folder: &Path,
    storage: &Path,
    taken: &HashSet<i32>,
) -> Result<i32, PcError> {
    let mut used = ids_beside(storage, folder);
    used.extend(taken);
    if let Some(id) = read_app_id(folder).filter(|id| !used.contains(id)) {
        return Ok(id);
    }
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let id = pick_id(&name, &used);
    fs::write(folder.join(ID_FILE), format!("{{\"{ID_KEY}\":{id}}}"))
        .map_err(|_| PcError::StorageUnreachable)?;
    Ok(id)
}

/// The id of a client the user typed or pasted, without the blanks around it. `BadClientId` when
/// it is empty, longer than `MAX_CLIENT_ID_CHARS`, or has a blank or control character inside.
pub(crate) fn validate_client_id(text: &str) -> Result<String, PcError> {
    let id = text.trim();
    let bad = id.is_empty()
        || id.chars().count() > MAX_CLIENT_ID_CHARS
        || id.chars().any(|c| c.is_whitespace() || c.is_control());
    if bad {
        Err(PcError::BadClientId)
    } else {
        Ok(id.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Result type of the tests.
    type Res = Result<(), Box<dyn std::error::Error>>;

    /// The object form, the bare number of older GameNative and spaces around are read; zero,
    /// negative, too large, fractional, text and a missing key are not ids.
    #[test]
    fn only_a_positive_32_bit_id_is_read() {
        assert_eq!(parse_app_id("{\"appId\": 42}"), Some(42));
        assert_eq!(parse_app_id(" 7\n"), Some(7));
        assert_eq!(parse_app_id("{\"appId\":2147483647}"), Some(i32::MAX));
        for bad in [
            "{\"appId\":0}",
            "{\"appId\":-5}",
            "{\"appId\":2147483648}",
            "{\"appId\":1.5}",
            "{\"appId\":\"9\"}",
            "{\"id\":9}",
            "[1]",
            "abc",
            "",
        ] {
            assert_eq!(parse_app_id(bad), None, "{bad:?}");
        }
    }

    /// The seed is stable, positive and depends on the name; a taken id moves to the next free
    /// one, and the numbers wrap after the largest `i32`.
    #[test]
    fn the_id_is_stable_positive_and_avoids_the_taken_ones() {
        let seed = seed_id("Super_Meat_Boy");
        assert!(seed > 0);
        assert_eq!(seed, seed_id("Super_Meat_Boy"));
        assert_ne!(seed, seed_id("Super_Meat_Girl"));
        assert_eq!(pick_id("Super_Meat_Boy", &[seed].into()), next_id(seed));
        let two: HashSet<i32> = [seed, next_id(seed)].into();
        assert_eq!(pick_id("Super_Meat_Boy", &two), next_id(next_id(seed)));
        assert_eq!(next_id(i32::MAX), 1);
        assert_eq!(next_id(1), 2);
    }

    /// A valid file is reused; one that collides with a sibling or `taken`, or that is malformed,
    /// is replaced by a fresh id written to the file.
    #[test]
    fn existing_files_are_reused_unless_taken_or_malformed() -> Res {
        let tmp = tempfile::tempdir()?;
        let storage = tmp.path();
        let game = storage.join("Game");
        fs::create_dir(&game)?;
        fs::write(game.join(ID_FILE), "{\"appId\": 555}")?;
        assert_eq!(ensure_app_id(&game, storage, &HashSet::new()), Ok(555));
        assert_eq!(fs::read_to_string(game.join(ID_FILE))?, "{\"appId\": 555}");
        let other = storage.join("Other");
        fs::create_dir(&other)?;
        fs::write(other.join(ID_FILE), "555")?;
        let fresh = ensure_app_id(&game, storage, &HashSet::new()).map_err(|e| e.code())?;
        assert_ne!(fresh, 555);
        assert_eq!(read_app_id(&game), Some(fresh));
        fs::write(game.join(ID_FILE), "not json")?;
        let again = ensure_app_id(&game, storage, &[555].into()).map_err(|e| e.code())?;
        assert_eq!(read_app_id(&game), Some(again));
        assert_eq!(again, fresh, "the same name gives the same first choice");
        Ok(())
    }

    /// The client's id is trimmed; empty, with a blank inside, with a control character or too
    /// long is `bad_client_id`.
    #[test]
    fn a_client_id_is_trimmed_and_checked() {
        assert_eq!(validate_client_id("  abc-123\n"), Ok("abc-123".into()));
        let long = "x".repeat(MAX_CLIENT_ID_CHARS + 1);
        for bad in ["", "   ", "a b", "a\tb", "a\u{0}b", long.as_str()] {
            assert_eq!(
                validate_client_id(bad),
                Err(PcError::BadClientId),
                "{bad:?}"
            );
        }
        assert!(validate_client_id(&"x".repeat(MAX_CLIENT_ID_CHARS)).is_ok());
    }
}
