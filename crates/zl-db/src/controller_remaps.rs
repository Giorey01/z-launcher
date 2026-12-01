//! Repository: the button remapping of each controller, as pairs of button names the core
//! defines (the physical button and the one it acts as).

use rusqlite::params;

use crate::db::Db;
use crate::error::DbError;

impl Db {
    /// The moved buttons of `controller`, as (physical, logical) names, by physical name.
    pub fn controller_remaps(&self, controller: &str) -> Result<Vec<(String, String)>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT physical, logical FROM controller_remaps WHERE controller = ?1
             ORDER BY physical",
        )?;
        let rows = stmt.query_map(params![controller], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Replaces the whole remapping of `controller` with `pairs` (physical, logical), in one
    /// transaction; an empty list removes it.
    pub fn set_controller_remaps(
        &self,
        controller: &str,
        pairs: &[(&str, &str)],
    ) -> Result<(), DbError> {
        self.transaction::<(), DbError>(|db| {
            db.conn.execute(
                "DELETE FROM controller_remaps WHERE controller = ?1",
                params![controller],
            )?;
            let mut stmt = db.conn.prepare_cached(
                "INSERT INTO controller_remaps (controller, physical, logical) VALUES (?1, ?2, ?3)",
            )?;
            for (physical, logical) in pairs {
                stmt.execute(params![controller, physical, logical])?;
            }
            Ok(())
        })
    }
}
