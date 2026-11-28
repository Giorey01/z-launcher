//! The pure decisions of the metadata orchestrator: which fields exist, whether a value from a
//! source is written into a field (the three modes of RF-19), and which sources a run asks.
//!
//! Nothing here touches the database or the network: `zl-core` reads the state of a field,
//! asks [`decide`], and acts on the answer. The cases are table-driven from
//! `fixtures/meta/decide.json`.

use zl_db::{MediaKind, MetaField, ScrapeMode, ScraperSource};

/// A field of a game that a source can fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    /// Name as a catalogue lists it.
    Title,
    /// Synopsis.
    Description,
    /// Release date or year.
    ReleaseDate,
    /// Developer.
    Developer,
    /// Publisher.
    Publisher,
    /// Genres.
    Genres,
    /// Number of players.
    Players,
    /// Rating.
    Rating,
    /// Cover image.
    Cover,
    /// Hero (background) image.
    Hero,
    /// Logo image.
    Logo,
}

impl Field {
    /// Every field, text first, in the order the settings list them.
    pub const ALL: [Field; 11] = [
        Field::Title,
        Field::Description,
        Field::ReleaseDate,
        Field::Developer,
        Field::Publisher,
        Field::Genres,
        Field::Players,
        Field::Rating,
        Field::Cover,
        Field::Hero,
        Field::Logo,
    ];

    /// Stable spelling, stored in the settings and used by the fixtures.
    pub fn as_str(self) -> &'static str {
        match self {
            Field::Title => "title",
            Field::Description => "description",
            Field::ReleaseDate => "release_date",
            Field::Developer => "developer",
            Field::Publisher => "publisher",
            Field::Genres => "genres",
            Field::Players => "players",
            Field::Rating => "rating",
            Field::Cover => "cover",
            Field::Hero => "hero",
            Field::Logo => "logo",
        }
    }

    /// Reads the stored spelling back.
    pub fn parse(text: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.as_str() == text)
    }

    /// The text field the user can protect with an override, `None` for an image.
    pub fn meta_field(self) -> Option<MetaField> {
        match self {
            Field::Title => Some(MetaField::Title),
            Field::Description => Some(MetaField::Description),
            Field::ReleaseDate => Some(MetaField::ReleaseDate),
            Field::Developer => Some(MetaField::Developer),
            Field::Publisher => Some(MetaField::Publisher),
            Field::Genres => Some(MetaField::Genres),
            Field::Players => Some(MetaField::Players),
            Field::Rating => Some(MetaField::Rating),
            Field::Cover | Field::Hero | Field::Logo => None,
        }
    }

    /// The kind of media that is this field, `None` for a text field.
    pub fn media_kind(self) -> Option<MediaKind> {
        match self {
            Field::Cover => Some(MediaKind::Icon),
            Field::Hero => Some(MediaKind::Hero),
            Field::Logo => Some(MediaKind::Logo),
            _ => None,
        }
    }
}

/// What a field holds when a source is about to write into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Current {
    /// Nothing, or blank.
    Empty,
    /// A value from before this run.
    Filled,
    /// A value a source of higher (or the same) priority wrote earlier in this same run.
    WrittenThisRun,
    /// A value a source of lower priority wrote earlier in this same run: sources run side by
    /// side, so a better one that finishes later takes the field over, as it would have first in
    /// a run one after the other.
    WrittenByLower,
}

impl Current {
    /// Reads the fixtures' spelling.
    pub fn parse(text: &str) -> Option<Current> {
        match text {
            "empty" => Some(Current::Empty),
            "filled" => Some(Current::Filled),
            "written" => Some(Current::WrittenThisRun),
            "written_lower" => Some(Current::WrittenByLower),
            _ => None,
        }
    }
}

/// How a run fills fields: the mode and, for [`ScrapeMode::ChosenFields`], which ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillPolicy {
    /// The mode.
    pub mode: ScrapeMode,
    /// The fields the user picked; read only in `ChosenFields` mode.
    pub chosen: Vec<Field>,
}

impl FillPolicy {
    /// Only the empty fields: what the automatic runs after a scan or hashing use.
    pub fn missing_only() -> FillPolicy {
        FillPolicy {
            mode: ScrapeMode::MissingOnly,
            chosen: Vec::new(),
        }
    }

    /// Every field replaced (the user's protected ones excepted).
    pub fn force_all() -> FillPolicy {
        FillPolicy {
            mode: ScrapeMode::ForceAll,
            chosen: Vec::new(),
        }
    }

    /// Whether a value from a source is written into `field` (see [`decide`]).
    pub fn allows(&self, field: Field, current: Current, protected: bool) -> bool {
        decide(self.mode, &self.chosen, field, current, protected)
    }

    /// Whether a run in this mode forgets earlier "no match" answers and asks again.
    pub fn asks_again(&self) -> bool {
        self.mode != ScrapeMode::MissingOnly
    }
}

/// Whether a value from a source is written into `field`.
///
/// A field the user protected (an override, or a media file they chose) is never written, in any
/// mode. A field a source of higher priority wrote earlier in the same run is left to it: the
/// best source that has a value wins, whatever the order they finish in (a field a lower one wrote
/// in the run is taken over as if it had been empty before the run, which `MissingOnly` allows
/// because that source could only write it there). Otherwise `MissingOnly` writes empty fields, `ChosenFields`
/// writes (and so replaces) the fields in `chosen` and no others, and `ForceAll` writes every
/// field.
pub fn decide(
    mode: ScrapeMode,
    chosen: &[Field],
    field: Field,
    current: Current,
    protected: bool,
) -> bool {
    if protected || current == Current::WrittenThisRun {
        return false;
    }
    match mode {
        ScrapeMode::MissingOnly => current != Current::Filled,
        ScrapeMode::ChosenFields => chosen.contains(&field),
        ScrapeMode::ForceAll => true,
    }
}

/// Whether the source needs the network.
pub fn needs_network(source: ScraperSource) -> bool {
    !matches!(source, ScraperSource::Esde | ScraperSource::User)
}

/// The sources the orchestrator knows, in the order they are asked unless the user changes it:
/// the user's own gamelists first, then the store, the checksum catalogue, the art, and last the
/// times to beat (the slowest source, which asks a website one game at a time), then the sources
/// added later (ScreenScraper needs the user's account). New sources are only ever appended, so an
/// order saved earlier keeps its meaning.
pub fn default_source_priority() -> Vec<ScraperSource> {
    vec![
        ScraperSource::Esde,
        ScraperSource::SteamStore,
        ScraperSource::LibretroDb,
        ScraperSource::SteamGridDb,
        ScraperSource::Hltb,
        ScraperSource::ScreenScraper,
        ScraperSource::Switch,
        ScraperSource::GameTdb,
        ScraperSource::Thumbnails,
    ]
}

/// The order of the sources a run follows, from what the user saved: unknown and repeated entries
/// dropped, and the sources the saved list does not know yet (added by an update) appended in
/// their default place.
pub fn normalize_order(saved: &[ScraperSource]) -> Vec<ScraperSource> {
    let mut order: Vec<ScraperSource> = Vec::new();
    for source in saved.iter().chain(default_source_priority().iter()) {
        if *source != ScraperSource::User && !order.contains(source) {
            order.push(*source);
        }
    }
    order
}

/// The sources a run asks and those it left out because of the connection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourcePlan {
    /// Asked, in order.
    pub run: Vec<ScraperSource>,
    /// Enabled but skipped: they need the network and the user wants downloads on an unmetered
    /// connection only.
    pub metered: Vec<ScraperSource>,
}

/// The sources of a run, in the user's order. `only` narrows the run to those sources (the
/// automatic runs ask one each); `unmetered` is what the app reports about the connection.
pub fn plan_sources(
    order: &[ScraperSource],
    disabled: &[ScraperSource],
    only: Option<&[ScraperSource]>,
    wifi_only: bool,
    unmetered: bool,
) -> SourcePlan {
    let mut plan = SourcePlan::default();
    for source in normalize_order(order) {
        if disabled.contains(&source) || only.is_some_and(|o| !o.contains(&source)) {
            continue;
        }
        if wifi_only && !unmetered && needs_network(source) {
            plan.metered.push(source);
        } else {
            plan.run.push(source);
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use serde::Deserialize;

    use super::*;

    /// One row of `fixtures/meta/decide.json`.
    #[derive(Deserialize)]
    struct Case {
        /// What the row checks.
        name: String,
        /// Mode spelling.
        mode: String,
        /// Chosen field spellings.
        chosen: Vec<String>,
        /// Field spelling.
        field: String,
        /// `empty`, `filled`, `written` or `written_lower`.
        current: String,
        /// Whether the user protected the field.
        protected: bool,
        /// The expected answer.
        write: bool,
    }

    /// Every case of the shared table gives its answer.
    #[test]
    fn decide_follows_the_table() -> Result<(), Box<dyn Error>> {
        let text = include_str!("../../../fixtures/meta/decide.json");
        let cases: Vec<Case> = serde_json::from_str(text)?;
        assert!(cases.len() >= 20, "the table must stay thorough");
        for c in cases {
            let mode = ScrapeMode::parse(&c.mode)?;
            let chosen: Vec<Field> = c.chosen.iter().filter_map(|f| Field::parse(f)).collect();
            assert_eq!(chosen.len(), c.chosen.len(), "{}: chosen fields", c.name);
            let field = Field::parse(&c.field).ok_or("field")?;
            let current = Current::parse(&c.current).ok_or("current")?;
            let got = decide(mode, &chosen, field, current, c.protected);
            assert_eq!(got, c.write, "{}", c.name);
        }
        Ok(())
    }

    /// Every field has a distinct spelling that reads back, and is text or art, never both.
    #[test]
    fn field_spellings_round_trip() {
        for field in Field::ALL {
            assert_eq!(Field::parse(field.as_str()), Some(field));
            assert_eq!(
                field.meta_field().is_some(),
                field.media_kind().is_none(),
                "{field:?} is text or art, never both"
            );
        }
    }

    /// A saved order keeps the user's choices and gains the sources it lacks.
    #[test]
    fn saved_order_is_completed() {
        let saved = [
            ScraperSource::LibretroDb,
            ScraperSource::User,
            ScraperSource::LibretroDb,
            ScraperSource::SteamGridDb,
        ];
        assert_eq!(
            normalize_order(&saved),
            vec![
                ScraperSource::LibretroDb,
                ScraperSource::SteamGridDb,
                ScraperSource::Esde,
                ScraperSource::SteamStore,
                ScraperSource::Hltb,
                ScraperSource::ScreenScraper,
                ScraperSource::Switch,
                ScraperSource::GameTdb,
                ScraperSource::Thumbnails,
            ]
        );
        assert_eq!(normalize_order(&[]), default_source_priority());
    }

    /// Disabled sources are left out, `only` narrows, and a metered line drops the network ones.
    #[test]
    fn plan_respects_switches_and_connection() {
        let all = default_source_priority();
        let disabled = [ScraperSource::SteamStore];
        let plan = plan_sources(&all, &disabled, None, false, false);
        assert_eq!(
            plan.run,
            vec![
                ScraperSource::Esde,
                ScraperSource::LibretroDb,
                ScraperSource::SteamGridDb,
                ScraperSource::Hltb,
                ScraperSource::ScreenScraper,
                ScraperSource::Switch,
                ScraperSource::GameTdb,
                ScraperSource::Thumbnails
            ]
        );
        assert!(plan.metered.is_empty());
        let only = [ScraperSource::SteamGridDb, ScraperSource::Esde];
        let plan = plan_sources(&all, &[], Some(&only), true, false);
        assert_eq!(plan.run, vec![ScraperSource::Esde]);
        assert_eq!(plan.metered, vec![ScraperSource::SteamGridDb]);
        let plan = plan_sources(&all, &[], Some(&only), true, true);
        assert_eq!(plan.run.len(), 2);
    }
}
