//! Jingles (RF-52): a short sound the user gives to a game or to a whole console, played when the
//! game sheet opens. A game's own jingle wins over its console's. Files live in the app's data
//! folder (`jingles/game-<id>.<ext>`, `jingles/platform-<id>.<ext>`); the core copies and finds
//! them, the app plays them.

use std::fs;
use std::path::{Path, PathBuf};

use zl_config::jingles::{JINGLES_DIR_NAME, JINGLE_EXTENSIONS, JINGLE_MAX_BYTES};

use crate::error::CoreError;
use crate::Service;

/// Who a jingle belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JingleTarget {
    /// One game, by row id.
    Game(i64),
    /// Every game of a console, by platform id (any alias; the canonical id is used).
    Platform(String),
}

/// A jingle found for a game, and whether it is the game's own or its console's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JingleSource {
    /// Absolute path of the audio file.
    pub path: String,
    /// `true` when the file belongs to the game's console, not to the game.
    pub from_platform: bool,
}

impl Service {
    /// Folder of the jingles.
    fn jingles_dir(&self) -> PathBuf {
        self.data_dir.join(JINGLES_DIR_NAME)
    }

    /// The file stem of a target: `game-<id>` or `platform-<canonical id>`.
    fn jingle_stem(&self, target: &JingleTarget) -> Result<String, CoreError> {
        match target {
            JingleTarget::Game(id) => Ok(format!("game-{id}")),
            JingleTarget::Platform(name) => {
                let id = self.canonical_id(&name.trim().to_lowercase());
                if id.is_empty() || id.contains('/') || id.contains("..") {
                    return Err(CoreError::InvalidInput);
                }
                Ok(format!("platform-{id}"))
            }
        }
    }

    /// The file of a stem, whatever its extension.
    fn jingle_file(&self, stem: &str) -> Option<PathBuf> {
        JINGLE_EXTENSIONS
            .iter()
            .map(|ext| self.jingles_dir().join(format!("{stem}.{ext}")))
            .find(|p| p.is_file())
    }

    /// Gives `target` the audio file at `source`, replacing its jingle. An extension that is not
    /// audio, or a file over the size limit, is `InvalidInput`.
    pub fn set_jingle(&self, target: &JingleTarget, source: &str) -> Result<(), CoreError> {
        let stem = self.jingle_stem(target)?;
        let source = Path::new(source);
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| JINGLE_EXTENSIONS.contains(&e.as_str()))
            .ok_or(CoreError::InvalidInput)?;
        let size = fs::metadata(source).map_err(|_| CoreError::NotFound)?.len();
        if size > JINGLE_MAX_BYTES {
            return Err(CoreError::InvalidInput);
        }
        self.clear_jingle(target)?;
        let dir = self.jingles_dir();
        fs::create_dir_all(&dir).map_err(|_| CoreError::Io)?;
        fs::copy(source, dir.join(format!("{stem}.{ext}"))).map_err(|_| CoreError::Io)?;
        Ok(())
    }

    /// Takes the jingle away from `target` (nothing happens when it has none).
    pub fn clear_jingle(&self, target: &JingleTarget) -> Result<(), CoreError> {
        let stem = self.jingle_stem(target)?;
        for ext in JINGLE_EXTENSIONS {
            let _ = fs::remove_file(self.jingles_dir().join(format!("{stem}.{ext}")));
        }
        Ok(())
    }

    /// The jingle of a game: its own, else its console's, else `None`.
    pub fn jingle_for_game(&self, game_id: i64) -> Result<Option<JingleSource>, CoreError> {
        let platform = self
            .db()
            .game(game_id)?
            .map(|g| g.platform_id)
            .ok_or(CoreError::NotFound)?;
        if let Some(path) = self.jingle_file(&format!("game-{game_id}")) {
            return Ok(Some(source_of(&path, false)));
        }
        let stem = self.jingle_stem(&JingleTarget::Platform(platform))?;
        Ok(self.jingle_file(&stem).map(|path| source_of(&path, true)))
    }

    /// Whether `target` has a jingle of its own.
    pub fn has_jingle(&self, target: &JingleTarget) -> Result<bool, CoreError> {
        Ok(self.jingle_file(&self.jingle_stem(target)?).is_some())
    }
}

/// A [`JingleSource`] for a file.
fn source_of(path: &Path, from_platform: bool) -> JingleSource {
    JingleSource {
        path: path.to_string_lossy().into_owned(),
        from_platform,
    }
}
