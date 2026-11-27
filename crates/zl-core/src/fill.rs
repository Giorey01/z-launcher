//! Writing what a source knows into the fields of a game, field by field, as the run's policy
//! allows (RF-19), never over a field the user protected (RF-20).
//!
//! Every source of the orchestrator goes through [`Service::apply_text`] (text) or asks
//! [`Fill::allows`] (images), so the decision lives in one place: `zl_meta::decide`. A [`Fill`]
//! lives for one run and remembers the fields a source already wrote, so a source of lower
//! priority never replaces what a better one just gave, even in force mode.

use std::cell::RefCell;
use std::collections::HashSet;

use zl_db::{GameMeta, MetaOverride, ScrapeMode, ScraperSource};
use zl_meta::{Current, Field, FillPolicy};

use crate::error::CoreError;
use crate::Service;

/// The policy of a run and the fields written so far in it.
pub(crate) struct Fill {
    /// How fields are filled.
    policy: FillPolicy,
    /// The (game, field) pairs a source wrote in this run.
    written: RefCell<HashSet<(i64, Field)>>,
    /// Whether sources ask again about games they answered "no match" for, whatever the policy
    /// (the user's "Run now").
    retry_unmatched: bool,
}

impl Fill {
    /// A fresh run under `policy`.
    pub(crate) fn new(policy: FillPolicy) -> Fill {
        Fill {
            policy,
            written: RefCell::new(HashSet::new()),
            retry_unmatched: false,
        }
    }

    /// This run asks again about remembered "no match" answers (a manual run) or not.
    pub(crate) fn retrying(mut self, retry: bool) -> Fill {
        self.retry_unmatched = retry;
        self
    }

    /// Whether remembered "no match" answers are asked again in this run.
    pub(crate) fn retries_unmatched(&self) -> bool {
        self.retry_unmatched || self.policy.asks_again()
    }

    /// Whether a value from a source goes into `field` of `game_id`, given whether the field
    /// holds a value (`held`) and whether the user protected it.
    pub(crate) fn allows(&self, game_id: i64, field: Field, held: bool, protected: bool) -> bool {
        let current = if self.written.borrow().contains(&(game_id, field)) {
            Current::WrittenThisRun
        } else if held {
            Current::Filled
        } else {
            Current::Empty
        };
        self.policy.allows(field, current, protected)
    }

    /// Remembers that `field` of `game_id` was written in this run.
    pub(crate) fn wrote(&self, game_id: i64, field: Field) {
        self.written.borrow_mut().insert((game_id, field));
    }

    /// How many fields were written so far.
    pub(crate) fn count(&self) -> u32 {
        u32::try_from(self.written.borrow().len()).unwrap_or(u32::MAX)
    }

    /// Whether the run replaces everything, so that even a slow source that already answered a
    /// game (HowLongToBeat) asks again. `ChosenFields` keeps to the fields it lists, which no
    /// such source writes.
    pub(crate) fn refreshes_all(&self) -> bool {
        self.policy.mode == ScrapeMode::ForceAll
    }

    /// Whether the policy asks sources again about games they answered "no match" for.
    pub(crate) fn asks_again(&self) -> bool {
        self.policy.asks_again()
    }
}

/// The text a source offers for one game; `None` is "does not know".
#[derive(Debug, Clone, Default)]
pub(crate) struct TextValues {
    /// Name in the catalogue.
    pub title: Option<String>,
    /// Synopsis.
    pub description: Option<String>,
    /// Release date or year.
    pub release_date: Option<String>,
    /// Developer.
    pub developer: Option<String>,
    /// Publisher.
    pub publisher: Option<String>,
    /// Genres.
    pub genres: Option<String>,
    /// Number of players.
    pub players: Option<u32>,
    /// Rating, 0 to 5.
    pub rating: Option<f32>,
}

/// Whether a stored value counts as a value (a blank string does not).
trait Held {
    /// True when there is something.
    fn held(&self) -> bool;
}

impl Held for Option<String> {
    /// A string with a visible character.
    fn held(&self) -> bool {
        self.as_deref().is_some_and(|v| !v.trim().is_empty())
    }
}

impl Held for Option<u32> {
    /// Any number.
    fn held(&self) -> bool {
        self.is_some()
    }
}

impl Held for Option<f32> {
    /// Any number.
    fn held(&self) -> bool {
        self.is_some()
    }
}

/// What is needed to decide on one game's fields.
struct Slot<'a> {
    /// The run.
    fill: &'a Fill,
    /// The game.
    game_id: i64,
    /// The user's overrides of the game.
    overrides: &'a [MetaOverride],
}

impl Slot<'_> {
    /// Writes `new` into `slot` when the policy allows; true when it wrote.
    fn put<T: Clone>(&self, field: Field, slot: &mut Option<T>, new: &Option<T>) -> bool
    where
        Option<T>: Held,
    {
        if !new.held() {
            return false;
        }
        let protected = field
            .meta_field()
            .is_some_and(|m| self.overrides.iter().any(|o| o.field == m));
        if !self
            .fill
            .allows(self.game_id, field, slot.held(), protected)
        {
            return false;
        }
        slot.clone_from(new);
        self.fill.wrote(self.game_id, field);
        true
    }
}

/// Puts every offered value that is allowed into `meta`; returns how many fields it wrote.
fn merge(meta: &mut GameMeta, values: &TextValues, slot: &Slot<'_>) -> u32 {
    let wrote = [
        slot.put(Field::Title, &mut meta.title, &values.title),
        slot.put(
            Field::Description,
            &mut meta.description,
            &values.description,
        ),
        slot.put(
            Field::ReleaseDate,
            &mut meta.release_date,
            &values.release_date,
        ),
        slot.put(Field::Developer, &mut meta.developer, &values.developer),
        slot.put(Field::Publisher, &mut meta.publisher, &values.publisher),
        slot.put(Field::Genres, &mut meta.genres, &values.genres),
        slot.put(Field::Players, &mut meta.players, &values.players),
        slot.put(Field::Rating, &mut meta.rating, &values.rating),
    ];
    u32::try_from(wrote.iter().filter(|w| **w).count()).unwrap_or(0)
}

impl Service {
    /// Writes what `source` knows about a game into the fields the run allows, keeping the
    /// user's overrides. Returns how many fields it wrote.
    pub(crate) fn apply_text(
        &self,
        game_id: i64,
        source: ScraperSource,
        values: &TextValues,
        fill: &Fill,
    ) -> Result<u32, CoreError> {
        let db = self.db();
        let overrides = db.meta_overrides(game_id)?;
        let mut meta = db.raw_game_meta(game_id)?.unwrap_or(GameMeta {
            game_id,
            ..GameMeta::default()
        });
        let slot = Slot {
            fill,
            game_id,
            overrides: &overrides,
        };
        let wrote = merge(&mut meta, values, &slot);
        if wrote > 0 {
            meta.source = source.as_str().to_string();
            db.save_game_meta(&meta, false)?;
        }
        Ok(wrote)
    }

    /// Whether any of `fields` of a game may be written by a source in this run: used to skip
    /// asking a source that could change nothing.
    pub(crate) fn text_wanted(
        &self,
        game_id: i64,
        fields: &[Field],
        fill: &Fill,
    ) -> Result<bool, CoreError> {
        let db = self.db();
        let overrides = db.meta_overrides(game_id)?;
        let meta = db.raw_game_meta(game_id)?.unwrap_or_default();
        Ok(fields.iter().any(|field| {
            let protected = field
                .meta_field()
                .is_some_and(|m| overrides.iter().any(|o| o.field == m));
            fill.allows(game_id, *field, held_in(&meta, *field), protected)
        }))
    }
}

/// Whether the stored metadata holds a value for a text field.
fn held_in(meta: &GameMeta, field: Field) -> bool {
    match field {
        Field::Title => meta.title.held(),
        Field::Description => meta.description.held(),
        Field::ReleaseDate => meta.release_date.held(),
        Field::Developer => meta.developer.held(),
        Field::Publisher => meta.publisher.held(),
        Field::Genres => meta.genres.held(),
        Field::Players => meta.players.held(),
        Field::Rating => meta.rating.held(),
        Field::Cover | Field::Hero | Field::Logo => false,
    }
}

#[cfg(test)]
mod tests {
    use zl_db::ScrapeMode;
    use zl_meta::{Field, FillPolicy};

    use super::*;

    /// A first write in a run blocks a second one to the same field, even in force mode.
    #[test]
    fn first_source_of_a_run_wins() {
        let fill = Fill::new(FillPolicy::force_all());
        assert!(fill.allows(1, Field::Genres, true, false));
        fill.wrote(1, Field::Genres);
        assert!(!fill.allows(1, Field::Genres, true, false));
        assert!(fill.allows(2, Field::Genres, true, false));
        assert!(fill.allows(1, Field::Developer, true, false));
        assert_eq!(fill.count(), 1);
    }

    /// Only the chosen fields are open in that mode, and a protected one never is.
    #[test]
    fn chosen_mode_opens_only_the_picked_fields() {
        let policy = FillPolicy {
            mode: ScrapeMode::ChosenFields,
            chosen: vec![Field::Cover],
        };
        let fill = Fill::new(policy);
        assert!(fill.allows(1, Field::Cover, true, false));
        assert!(!fill.allows(1, Field::Cover, true, true));
        assert!(!fill.allows(1, Field::Hero, false, false));
    }
}
