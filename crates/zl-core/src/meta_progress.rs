//! The progress of a metadata run whose sources work side by side: each source reports its own
//! games through a [`SourceProgress`], the [`Tracker`] keeps one row per source, sums them into
//! the overall progress and passes both on to the app, held back to a few events a second.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use zl_config::meta as cfg;
use zl_db::ScraperSource;

use crate::orchestrator::SourceStatus;
use crate::scrape::{ScrapeProgress, SourceState};

/// What the tracker knows of one source.
struct Row {
    /// The source.
    source: ScraperSource,
    /// Games finished.
    done: u32,
    /// Games to go through.
    total: u32,
    /// What it is doing.
    state: SourceState,
    /// When the app was last told about it.
    last_sent: Option<Instant>,
}

/// The rows of a run, one per source that runs or waits.
pub(crate) struct Tracker<'a> {
    /// Where the events go.
    out: &'a dyn ScrapeProgress,
    /// The rows; one lock keeps the events the app gets in order.
    rows: Mutex<Vec<Row>>,
    /// The least time between two events of one source.
    gap: Duration,
}

impl<'a> Tracker<'a> {
    /// A tracker for `running` sources (each with `games` to go through) and `waiting` ones that
    /// wait for an unmetered connection; the app is told about all of them at once.
    pub(crate) fn new(
        out: &'a dyn ScrapeProgress,
        running: &[ScraperSource],
        waiting: &[ScraperSource],
        games: u32,
    ) -> Tracker<'a> {
        let row = |source, total, state| Row {
            source,
            done: 0,
            total,
            state,
            last_sent: None,
        };
        let mut rows: Vec<Row> = running
            .iter()
            .map(|s| row(*s, games, SourceState::Running))
            .collect();
        rows.extend(
            waiting
                .iter()
                .map(|s| row(*s, 0, SourceState::WaitingForWifi)),
        );
        let tracker = Tracker {
            out,
            rows: Mutex::new(rows),
            gap: Duration::from_millis(cfg::PROGRESS_MIN_INTERVAL_MS),
        };
        tracker.announce();
        tracker
    }

    /// Tells the app about every row and the sum.
    fn announce(&self) {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        for row in rows.iter_mut() {
            row.last_sent = Some(now);
            self.out
                .on_source_progress(row.source, row.done, row.total, row.state);
        }
        self.send_overall(&rows);
    }

    /// Sends the sum of the rows.
    fn send_overall(&self, rows: &[Row]) {
        let (done, total) = rows.iter().fold((0u32, 0u32), |(d, t), r| {
            (d.saturating_add(r.done), t.saturating_add(r.total))
        });
        self.out.on_overall_progress(done, total);
    }

    /// The view `source` reports through.
    pub(crate) fn source(&self, source: ScraperSource) -> SourceProgress<'_, 'a> {
        SourceProgress {
            tracker: self,
            source,
        }
    }

    /// Records `done` of `total` for `source`; the app hears of it unless the last event of the
    /// source is too recent and the source is not at its last game.
    fn moved(&self, source: ScraperSource, done: u32, total: u32) {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(row) = rows.iter_mut().find(|r| r.source == source) else {
            return;
        };
        row.done = done;
        row.total = total;
        let due = row.last_sent.is_none_or(|at| at.elapsed() >= self.gap);
        if !(due || done >= total) {
            return;
        }
        row.last_sent = Some(Instant::now());
        let (state, done, total) = (row.state, row.done, row.total);
        self.out.on_source_progress(source, done, total, state);
        self.send_overall(&rows);
    }

    /// The source ended in `status`: its row is final and the app hears of it at once. A source
    /// that went through every game counts them all, so the sum reaches its total.
    pub(crate) fn ended(&self, source: ScraperSource, status: SourceStatus) {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(row) = rows.iter_mut().find(|r| r.source == source) else {
            return;
        };
        row.state = state_of(status);
        if status == SourceStatus::Done {
            row.done = row.total;
        }
        self.out
            .on_source_progress(source, row.done, row.total, row.state);
        self.send_overall(&rows);
    }

    /// Whether the user asked to stop.
    fn is_cancelled(&self) -> bool {
        self.out.is_cancelled()
    }
}

/// The state a source that ended in `status` shows.
pub(crate) fn state_of(status: SourceStatus) -> SourceState {
    match status {
        SourceStatus::Done => SourceState::Done,
        SourceStatus::Metered => SourceState::WaitingForWifi,
        SourceStatus::QuotaReached => SourceState::QuotaReached,
        SourceStatus::RateLimited => SourceState::RateLimited,
        SourceStatus::Unavailable => SourceState::Unavailable,
        SourceStatus::Cancelled => SourceState::Cancelled,
        SourceStatus::MissingKey | SourceStatus::KeyRefused | SourceStatus::Offline => {
            SourceState::Failed
        }
    }
}

/// What one source of a run is given as its [`ScrapeProgress`].
pub(crate) struct SourceProgress<'t, 'a> {
    /// The run.
    tracker: &'t Tracker<'a>,
    /// The source it is for.
    source: ScraperSource,
}

impl ScrapeProgress for SourceProgress<'_, '_> {
    /// Passes the count to the tracker.
    fn on_game(&self, done: u32, total: u32) {
        self.tracker.moved(self.source, done, total);
    }

    /// Asks the app.
    fn is_cancelled(&self) -> bool {
        self.tracker.is_cancelled()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// Remembers what the app was told.
    #[derive(Default)]
    struct Log {
        /// Events of sources.
        rows: Mutex<Vec<(ScraperSource, u32, u32, SourceState)>>,
        /// Sums.
        sums: Mutex<Vec<(u32, u32)>>,
    }

    impl ScrapeProgress for Log {
        fn on_game(&self, _: u32, _: u32) {}
        fn is_cancelled(&self) -> bool {
            false
        }
        fn on_source_progress(&self, s: ScraperSource, d: u32, t: u32, st: SourceState) {
            self.rows
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((s, d, t, st));
        }
        fn on_overall_progress(&self, d: u32, t: u32) {
            self.sums
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((d, t));
        }
    }

    /// A thousand games in a burst reach the app as a handful of events, the last game and the
    /// end of the source among them, and the sum follows both sources.
    #[test]
    fn bursts_are_thinned_and_the_ends_are_not() {
        let log = Log::default();
        let (a, b) = (ScraperSource::Hltb, ScraperSource::Switch);
        let tracker = Tracker::new(&log, &[a], &[b], 1000);
        let progress = tracker.source(a);
        for n in 1..=1000 {
            progress.on_game(n, 1000);
        }
        tracker.ended(a, SourceStatus::Done);
        let rows = log
            .rows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let of_a: Vec<_> = rows.iter().filter(|r| r.0 == a).collect();
        assert!(of_a.len() < 10, "{}", of_a.len());
        assert_eq!(of_a[0].1, 0, "announced at the start");
        assert!(of_a
            .iter()
            .any(|r| r.1 == 1000 && r.3 == SourceState::Running));
        assert_eq!(of_a.last().map(|r| r.3), Some(SourceState::Done));
        assert_eq!(
            rows.iter().find(|r| r.0 == b).map(|r| r.3),
            Some(SourceState::WaitingForWifi)
        );
        assert_eq!(
            log.sums
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .last(),
            Some(&(1000, 1000))
        );
    }

    /// Every way a source can end maps to one of the states the page shows.
    #[test]
    fn statuses_map_to_states() {
        assert_eq!(
            state_of(SourceStatus::QuotaReached),
            SourceState::QuotaReached
        );
        assert_eq!(
            state_of(SourceStatus::RateLimited),
            SourceState::RateLimited
        );
        assert_eq!(
            state_of(SourceStatus::Unavailable),
            SourceState::Unavailable
        );
        assert_eq!(state_of(SourceStatus::Offline), SourceState::Failed);
        assert_eq!(state_of(SourceStatus::MissingKey), SourceState::Failed);
        assert_eq!(state_of(SourceStatus::Done), SourceState::Done);
    }
}
