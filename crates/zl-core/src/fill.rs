//! Writing what a source knows into the fields of a game, field by field, as the run's policy
//! allows (RF-19), never over a field the user protected (RF-20).
//!
//! Every source of the orchestrator goes through [`Service::apply_text`] (text) or asks
//! [`Fill::allows`] (images), so the decision lives in one place: `zl_meta::decide`. A [`Fill`]
//! lives for one run and remembers, for each field, the priority of the source that wrote it.
//! The sources of a run work side by side and finish in any order, so a source never replaces
//! what a better one gave (even in force mode) and takes over what a worse one gave: the outcome
//! is the one of a run in priority order.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use zl_db::{GameMeta, MetaOverride, ScrapeMode, ScraperSource};
use zl_meta::{Current, Field, FillPolicy};

use crate::error::CoreError;
use crate::libretro::now_secs;
use crate::Service;

/// What every source of one run shares.
struct Shared {
    /// How fields are filled.
    policy: FillPolicy,
    /// The sources of the run, best first: a source's priority is its place here.
    order: Vec<ScraperSource>,
    /// The priority (place in `order`, 0 is best) of the source that wrote each (game, field).
    written: Mutex<HashMap<(i64, Field), usize>>,
    /// How many fields each source wrote.
    counts: Mutex<HashMap<ScraperSource, u32>>,
    /// Whether sources ask again about games they answered "no match" for, whatever the policy
    /// (the user's "Run now").
    retry_unmatched: bool,
}

/// The policy of a run and the fields written so far in it, seen by one source.
#[derive(Clone)]
pub(crate) struct Fill {
    /// The run.
    shared: Arc<Shared>,
    /// The source this view writes for, `None` outside the orchestrator.
    source: Option<ScraperSource>,
    /// Its priority, 0 is best.
    rank: usize,
}

impl Fill {
    /// A fresh run under `policy` for one source (or a standalone one).
    pub(crate) fn new(policy: FillPolicy) -> Fill {
        Fill::of_run(policy, Vec::new())
    }

    /// A fresh run under `policy` whose sources, best first, are `order`. Use
    /// [`Fill::for_source`] to get the view of each.
    pub(crate) fn of_run(policy: FillPolicy, order: Vec<ScraperSource>) -> Fill {
        Fill {
            shared: Arc::new(Shared {
                policy,
                order,
                written: Mutex::new(HashMap::new()),
                counts: Mutex::new(HashMap::new()),
                retry_unmatched: false,
            }),
            source: None,
            rank: 0,
        }
    }

    /// This run asks again about remembered "no match" answers (a manual run) or not. Call it
    /// before the run is shared.
    pub(crate) fn retrying(mut self, retry: bool) -> Fill {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.retry_unmatched = retry;
        }
        self
    }

    /// The view of `source`: the same run, with the priority the run gives it (sources the run
    /// does not list come last).
    pub(crate) fn for_source(&self, source: ScraperSource) -> Fill {
        let rank = self
            .shared
            .order
            .iter()
            .position(|s| *s == source)
            .unwrap_or(self.shared.order.len());
        Fill {
            shared: Arc::clone(&self.shared),
            source: Some(source),
            rank,
        }
    }

    /// Whether remembered "no match" answers are asked again in this run.
    pub(crate) fn retries_unmatched(&self) -> bool {
        self.shared.retry_unmatched || self.shared.policy.asks_again()
    }

    /// Whether a value from this source goes into `field` of `game_id`, given whether the field
    /// holds a value (`held`) and whether the user protected it.
    pub(crate) fn allows(&self, game_id: i64, field: Field, held: bool, protected: bool) -> bool {
        let writer = self.written().get(&(game_id, field)).copied();
        let current = match writer {
            Some(rank) if rank <= self.rank => Current::WrittenThisRun,
            Some(_) => Current::WrittenByLower,
            None if held => Current::Filled,
            None => Current::Empty,
        };
        self.shared.policy.allows(field, current, protected)
    }

    /// Remembers that this source wrote `field` of `game_id` in this run.
    pub(crate) fn wrote(&self, game_id: i64, field: Field) {
        self.written().insert((game_id, field), self.rank);
        if let Some(source) = self.source {
            *self
                .shared
                .counts
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(source)
                .or_insert(0) += 1;
        }
    }

    /// The fields written so far in this run: by this source, or by every one when the view is
    /// not a source's.
    pub(crate) fn count(&self) -> u32 {
        let Some(source) = self.source else {
            return u32::try_from(self.written().len()).unwrap_or(u32::MAX);
        };
        let counts = self
            .shared
            .counts
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        counts.get(&source).copied().unwrap_or(0)
    }

    /// The (game, field) pairs written so far, locked.
    fn written(&self) -> std::sync::MutexGuard<'_, HashMap<(i64, Field), usize>> {
        self.shared
            .written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the run replaces everything, so that even a slow source that already answered a
    /// game (HowLongToBeat) asks again. `ChosenFields` keeps to the fields it lists, which no
    /// such source writes.
    pub(crate) fn refreshes_all(&self) -> bool {
        self.shared.policy.mode == ScrapeMode::ForceAll
    }

    /// Whether the policy asks sources again about games they answered "no match" for.
    pub(crate) fn asks_again(&self) -> bool {
        self.shared.policy.asks_again()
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

/// Puts every offered value that is allowed into `meta`; returns the fields it wrote.
fn merge(meta: &mut GameMeta, values: &TextValues, slot: &Slot<'_>) -> Vec<Field> {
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
    let fields = [
        Field::Title,
        Field::Description,
        Field::ReleaseDate,
        Field::Developer,
        Field::Publisher,
        Field::Genres,
        Field::Players,
        Field::Rating,
    ];
    fields
        .into_iter()
        .zip(wrote)
        .filter_map(|(field, done)| done.then_some(field))
        .collect()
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
        if !wrote.is_empty() {
            meta.source = source.as_str().to_string();
            db.save_game_meta(&meta, false)?;
            let at = now_secs();
            for field in &wrote {
                db.record_field_source(game_id, field.as_str(), source.as_str(), at)?;
            }
        }
        Ok(u32::try_from(wrote.len()).unwrap_or(u32::MAX))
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

    /// The views of a run give the same winner whichever source writes first: a worse source
    /// that arrives first is taken over, a worse one that arrives later is kept out, and each
    /// source counts its own fields.
    #[test]
    fn the_better_source_wins_in_any_arrival_order() {
        let order = vec![ScraperSource::Esde, ScraperSource::LibretroDb];
        for policy in [FillPolicy::missing_only(), FillPolicy::force_all()] {
            let run = Fill::of_run(policy.clone(), order.clone());
            let (better, worse) = (
                run.for_source(ScraperSource::Esde),
                run.for_source(ScraperSource::LibretroDb),
            );
            assert!(worse.allows(1, Field::Genres, false, false));
            worse.wrote(1, Field::Genres);
            assert!(better.allows(1, Field::Genres, true, false), "takes over");
            better.wrote(1, Field::Genres);
            assert!(!worse.allows(1, Field::Genres, true, false), "kept out");
            assert!(!better.allows(1, Field::Genres, true, true), "protected");
            assert_eq!((better.count(), worse.count()), (1, 1));

            let run = Fill::of_run(policy, order.clone());
            let (better, worse) = (
                run.for_source(ScraperSource::Esde),
                run.for_source(ScraperSource::LibretroDb),
            );
            better.wrote(1, Field::Genres);
            assert!(!worse.allows(1, Field::Genres, true, false));
            assert!(worse.allows(1, Field::Developer, false, false));
        }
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
