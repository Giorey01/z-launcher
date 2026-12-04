//! What the searches for an emulator's folder found, kept between calls (`docs/spec/saves.md`
//! §4): the search reads hundreds of folders, and the grid of the Saves Pod and the saves of each
//! game would repeat it at every opening. A folder found is checked again before it is used. A
//! search that found nothing holds until the app says the files may have changed
//! ([`FoundBases::forget_misses`]): an emulator makes its folder only while the user is in it.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// What is remembered for an emulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Recall {
    /// A folder found earlier: to check before use.
    Found(String),
    /// A search that found nothing: no need to search again.
    Missed,
}

/// The answers of the searches, by emulator id. It lives as long as the app's core.
#[derive(Debug, Default)]
pub struct FoundBases {
    /// The folder found for each emulator searched, `None` when the search found nothing.
    answers: Mutex<HashMap<String, Option<String>>>,
}

impl FoundBases {
    /// What is known of `emulator`; `None` when it must be searched.
    pub(crate) fn recall(&self, emulator: &str) -> Option<Recall> {
        let answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        Some(match answers.get(emulator)? {
            Some(base) => Recall::Found(base.clone()),
            None => Recall::Missed,
        })
    }

    /// Remembers what a search for `emulator` answered.
    pub(crate) fn remember(&self, emulator: &str, base: Option<&str>) {
        self.answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(emulator.to_string(), base.map(str::to_string));
    }

    /// Forgets the searches that found nothing: the user may have opened an emulator since.
    pub fn forget_misses(&self) {
        self.answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|_, base| base.is_some());
    }

    /// Forgets everything: the user chose or removed a folder, or added a ROM folder.
    pub fn forget(&self) {
        self.answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_found_outlives_the_misses_and_forget_clears_all() {
        let memory = FoundBases::default();
        assert_eq!(memory.recall("a"), None);
        memory.remember("a", Some("/s/A"));
        memory.remember("b", None);
        assert_eq!(memory.recall("b"), Some(Recall::Missed));
        memory.forget_misses();
        assert_eq!(memory.recall("a"), Some(Recall::Found("/s/A".into())));
        assert_eq!(memory.recall("b"), None);
        memory.forget();
        assert_eq!(memory.recall("a"), None);
    }
}
