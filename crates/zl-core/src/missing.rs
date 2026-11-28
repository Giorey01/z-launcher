//! Games that disappeared from disk (RF-03): the list the settings show and their removal.
//! A rescan flags them and restores them when the files come back; only the user deletes rows.

use crate::error::CoreError;
use crate::types::GameEntry;
use crate::Service;

impl Service {
    /// The games flagged missing by the last scans, ordered by console and then title. The
    /// caller groups them by `platform_id`.
    pub fn missing_games(&self) -> Result<Vec<GameEntry>, CoreError> {
        let mut out: Vec<GameEntry> = self
            .listed_games_with(None, true)?
            .into_iter()
            .filter(|g| g.missing)
            .collect();
        out.sort_by(|a, b| {
            (
                a.platform_name.to_lowercase(),
                a.display_title.to_lowercase(),
            )
                .cmp(&(
                    b.platform_name.to_lowercase(),
                    b.display_title.to_lowercase(),
                ))
        });
        Ok(out)
    }

    /// Removes the given games from the library for good, but only those that are still flagged
    /// missing. Returns how many were removed.
    pub fn remove_missing_games(&self, ids: &[i64]) -> Result<u32, CoreError> {
        let removed = self.db().delete_missing_games(ids)?;
        Ok(u32::try_from(removed).unwrap_or(u32::MAX))
    }
}
