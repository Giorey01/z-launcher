//! The user's choices about the overlays shown during a game (`docs/spec/overlay.md`): the master
//! switch, which overlays are on and in what order. The overlays themselves come from the Pods and
//! are known to the app only, which passes their keys; this module keeps the choices and puts the
//! known overlays in order.
//!
//! A key is the Pod id, a colon and the overlay's own id. Keys never contain a comma, which is what
//! the stored lists are split on.

use zl_config::overlay as cfg;

use crate::error::CoreError;
use crate::Service;

/// Setting key of the master switch.
const KEY_ENABLED: &str = "overlay_enabled";
/// Setting key of the order the user gave (comma separated keys).
const KEY_ORDER: &str = "overlay_order";
/// Setting key of the overlays the user turned off (comma separated keys).
const KEY_OFF: &str = "overlay_off";

/// One overlay of the settings page: its key and whether it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayChoice {
    /// The overlay's key.
    pub key: String,
    /// Whether the user wants it shown (the master switch is separate).
    pub on: bool,
}

/// Splits a stored list, leaving out empty entries.
fn split(stored: Option<String>) -> Vec<String> {
    stored
        .unwrap_or_default()
        .split(',')
        .filter(|k| !k.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `key` is something the settings may store.
fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= cfg::MAX_OVERLAY_KEY_BYTES && !key.contains(',')
}

/// The overlays in the order to show them: the ones of `order` that are `known`, then the known
/// ones the user never placed, in the order they were given. At most [`cfg::MAX_OVERLAYS`].
fn resolve(known: &[String], order: &[String], off: &[String]) -> Vec<OverlayChoice> {
    let placed = order.iter().filter(|k| known.contains(k));
    let unplaced = known.iter().filter(|k| !order.contains(k));
    let mut seen: Vec<&String> = Vec::new();
    for key in placed.chain(unplaced) {
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    seen.into_iter()
        .take(cfg::MAX_OVERLAYS)
        .map(|key| OverlayChoice {
            key: key.clone(),
            on: !off.contains(key),
        })
        .collect()
}

impl Service {
    /// Whether overlays are on at all; off until the user turns them on.
    pub fn overlays_enabled(&self) -> Result<bool, CoreError> {
        let stored = self.db().setting(KEY_ENABLED)?;
        Ok(stored.map_or(cfg::OVERLAYS_ENABLED_DEFAULT, |v| v == "1"))
    }

    /// Turns overlays on or off as a whole.
    pub fn set_overlays_enabled(&self, enabled: bool) -> Result<(), CoreError> {
        self.db()
            .set_setting(KEY_ENABLED, if enabled { "1" } else { "0" })?;
        Ok(())
    }

    /// The `known` overlays in the user's order, each with its switch.
    pub fn overlay_choices(&self, known: &[String]) -> Result<Vec<OverlayChoice>, CoreError> {
        let db = self.db();
        let order = split(db.setting(KEY_ORDER)?);
        let off = split(db.setting(KEY_OFF)?);
        Ok(resolve(known, &order, &off))
    }

    /// Turns one overlay on or off.
    pub fn set_overlay_on(&self, key: &str, on: bool) -> Result<(), CoreError> {
        if !valid_key(key) {
            return Err(CoreError::InvalidInput);
        }
        let db = self.db();
        let mut off = split(db.setting(KEY_OFF)?);
        off.retain(|k| k != key);
        if !on {
            off.push(key.to_string());
        }
        db.set_setting(KEY_OFF, &off.join(","))?;
        Ok(())
    }

    /// Moves one of the `known` overlays to `position` (0 is the first), clamped to the list, and
    /// keeps the whole order the user now has.
    pub fn move_overlay(
        &self,
        key: &str,
        position: usize,
        known: &[String],
    ) -> Result<(), CoreError> {
        if !valid_key(key) || !known.iter().any(|k| k == key) {
            return Err(CoreError::InvalidInput);
        }
        let db = self.db();
        let order = split(db.setting(KEY_ORDER)?);
        let off = split(db.setting(KEY_OFF)?);
        let mut keys: Vec<String> = resolve(known, &order, &off)
            .into_iter()
            .map(|c| c.key)
            .collect();
        keys.retain(|k| k != key);
        keys.insert(position.min(keys.len()), key.to_string());
        db.set_setting(KEY_ORDER, &keys.join(","))?;
        Ok(())
    }

    /// Whether the games of a platform (an id or an alias) use both screens of a dual-screen
    /// handheld, so the second display is not free for the dashboard. Unknown platforms: `false`.
    pub fn platform_uses_both_screens(&self, platform: &str) -> bool {
        self.platform_db()
            .platform(platform)
            .is_some_and(|p| p.uses_both_screens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns string literals into the owned keys the functions take.
    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|k| (*k).to_string()).collect()
    }

    /// The keys of a resolved list, in order.
    fn order_of(list: &[OverlayChoice]) -> Vec<&str> {
        list.iter().map(|c| c.key.as_str()).collect()
    }

    /// New overlays come after the ones the user placed, and a placed one that is no longer
    /// installed disappears.
    #[test]
    fn placed_overlays_come_first_and_the_missing_ones_go() {
        let known = keys(&["a:x", "b:y", "c:z"]);
        let resolved = resolve(&known, &keys(&["c:z", "gone:q", "a:x"]), &[]);
        assert_eq!(order_of(&resolved), ["c:z", "a:x", "b:y"]);
    }

    /// The off list turns overlays off without removing them from the list.
    #[test]
    fn off_overlays_stay_listed() {
        let known = keys(&["a:x", "b:y"]);
        let resolved = resolve(&known, &[], &keys(&["b:y"]));
        assert_eq!(
            resolved,
            vec![
                OverlayChoice {
                    key: "a:x".into(),
                    on: true
                },
                OverlayChoice {
                    key: "b:y".into(),
                    on: false
                },
            ]
        );
    }

    /// A crowded build is cut at the limit, and a repeated key counts once.
    #[test]
    fn the_list_is_cut_at_the_limit_and_has_no_repeats() {
        let many: Vec<String> = (0..cfg::MAX_OVERLAYS + 3)
            .map(|i| format!("p:{i}"))
            .collect();
        assert_eq!(resolve(&many, &[], &[]).len(), cfg::MAX_OVERLAYS);
        let twice = keys(&["a:x", "a:x"]);
        assert_eq!(order_of(&resolve(&twice, &[], &[])), ["a:x"]);
    }

    /// Keys the stored lists cannot hold are refused.
    #[test]
    fn keys_with_commas_or_too_long_are_refused() {
        assert!(valid_key("pod:one"));
        assert!(!valid_key(""));
        assert!(!valid_key("a,b"));
        assert!(!valid_key(&"k".repeat(cfg::MAX_OVERLAY_KEY_BYTES + 1)));
    }
}
