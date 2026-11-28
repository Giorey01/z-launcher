//! The user's choices for the metadata orchestrator, kept in the settings table: the order of the
//! sources, which are on, the mode and fields of the runs the user starts, and whether downloads
//! wait for an unmetered connection. The SteamGridDB key lives in the secret store.

use zl_db::{ScrapeMode, ScraperSource};
use zl_meta::{normalize_order, Field};

use crate::error::CoreError;
use crate::secrets::SECRET_STEAMGRIDDB;
use crate::types::ScraperConfig;
use crate::Service;

/// Setting key of the source order (a JSON list of spellings).
const KEY_SOURCES: &str = "scraper.sources_order";
/// Setting key of the sources switched off (a JSON list of spellings).
const KEY_DISABLED: &str = "scraper.sources_disabled";
/// Setting key of the mode of the user's runs.
const KEY_MODE: &str = "scraper.mode";
/// Setting key of the fields of the `ChosenFields` mode (a JSON list of spellings).
const KEY_FIELDS: &str = "scraper.chosen_fields";
/// Setting key of the unmetered-only switch (`true` or `false`).
const KEY_WIFI_ONLY: &str = "scraper.wifi_only";

/// A JSON list of spellings as the items `read` understands, empty when absent or broken.
fn list_of<T>(text: Option<String>, read: impl Fn(&str) -> Option<T>) -> Vec<T> {
    text.and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .map(|items| items.iter().filter_map(|i| read(i)).collect())
        .unwrap_or_default()
}

/// A list of spellings as JSON.
fn json_of<'a>(items: impl Iterator<Item = &'a str>) -> Result<String, CoreError> {
    serde_json::to_string(&items.collect::<Vec<_>>()).map_err(|_| CoreError::Database)
}

impl Service {
    /// Reads the orchestrator settings; a source an update added is appended to the saved order,
    /// and downloads wait for an unmetered connection unless the user switched that off.
    pub fn scraper_config(&self) -> Result<ScraperConfig, CoreError> {
        let db = self.db();
        let get = |k: &str| db.setting(k).map(|v| v.filter(|s| !s.is_empty()));
        let order = list_of(get(KEY_SOURCES)?, |s| ScraperSource::parse(s).ok());
        let disabled = list_of(get(KEY_DISABLED)?, |s| ScraperSource::parse(s).ok());
        let chosen = list_of(get(KEY_FIELDS)?, Field::parse);
        let mode = get(KEY_MODE)?
            .and_then(|s| ScrapeMode::parse(&s).ok())
            .unwrap_or(ScrapeMode::MissingOnly);
        let wifi_only = get(KEY_WIFI_ONLY)?.is_none_or(|s| s != "false");
        drop(db);
        Ok(ScraperConfig {
            sources_order: normalize_order(&order),
            disabled_sources: disabled,
            mode,
            chosen_fields: chosen,
            wifi_only,
            steamgriddb_key: self.secret(SECRET_STEAMGRIDDB),
        })
    }

    /// Saves the orchestrator settings (and the SteamGridDB key).
    pub fn set_scraper_config(&self, config: &ScraperConfig) -> Result<(), CoreError> {
        let db = self.db();
        let order = json_of(config.sources_order.iter().map(|s| s.as_str()))?;
        let disabled = json_of(config.disabled_sources.iter().map(|s| s.as_str()))?;
        let fields = json_of(config.chosen_fields.iter().map(|f| f.as_str()))?;
        db.set_setting(KEY_SOURCES, &order)?;
        db.set_setting(KEY_DISABLED, &disabled)?;
        db.set_setting(KEY_FIELDS, &fields)?;
        db.set_setting(KEY_MODE, config.mode.as_str())?;
        db.set_setting(KEY_WIFI_ONLY, &config.wifi_only.to_string())?;
        drop(db);
        let key = config.steamgriddb_key.as_deref().filter(|k| !k.is_empty());
        self.set_secret(SECRET_STEAMGRIDDB, key)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use zl_db::ScraperSource;

    use crate::Service;

    /// A saved order from before a source existed gains it, and an unreadable list falls back.
    #[test]
    fn old_saved_order_is_completed() -> Result<(), Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let service = Service::open(dir.path())?;
        service.db().set_setting(
            super::KEY_SOURCES,
            r#"["libretrodb","steamgriddb","nonsense"]"#,
        )?;
        let order = service.scraper_config()?.sources_order;
        assert_eq!(order.len(), zl_meta::default_source_priority().len());
        assert_eq!(
            order[..2],
            [ScraperSource::LibretroDb, ScraperSource::SteamGridDb]
        );
        service.db().set_setting(super::KEY_SOURCES, "not json")?;
        assert_eq!(
            service.scraper_config()?.sources_order,
            zl_meta::default_source_priority()
        );
        Ok(())
    }
}
