//! Asking the sources gently: the saved answer is used while it is fresh, a request carries the
//! saved `ETag`, and a host that said "too many requests" is left alone for the rest of the run.

use std::collections::HashSet;

use zl_config::emulators::CACHE_TTL_SECS;
use zl_net::HttpClient;
use zl_platforms::ReleaseSource;

use crate::cache::{Cache, Entry};
use crate::feeds::{fetch, request_url, Fetched};
use crate::model::{LatestRelease, Problem};

/// How much the network may be used by a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Only the saved answers: the list opens at once, offline too.
    Cached,
    /// The sources whose answer is older than [`CACHE_TTL_SECS`] are asked again: the automatic
    /// check.
    Due,
    /// Every source is asked again (with its `ETag`, so an unchanged one costs nothing): the
    /// check the user asked for.
    Force,
}

/// What a lookup found: the release when there is one (possibly a saved one), and the problem
/// that kept it from being up to date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    /// The latest release known for the source.
    pub latest: Option<LatestRelease>,
    /// Why the source could not be asked, or its answer not read.
    pub problem: Option<Problem>,
}

/// The sources of one run, with the answers saved so far.
pub struct Fetcher<'a> {
    /// The HTTP client.
    client: &'a dyn HttpClient,
    /// The saved answers, updated as the run goes.
    cache: &'a mut Cache,
    /// Unix seconds now.
    now: u64,
    /// How much of the network the run may use.
    mode: Mode,
    /// Hosts that refused for asking too much: not asked again in this run.
    blocked: HashSet<String>,
    /// Sources that agreed (an answer or "unchanged"), to tell an offline run from a real one.
    answered: usize,
}

impl<'a> Fetcher<'a> {
    /// A run at `now` over the saved `cache`.
    pub fn new(client: &'a dyn HttpClient, cache: &'a mut Cache, now: u64, mode: Mode) -> Self {
        Self {
            client,
            cache,
            now,
            mode,
            blocked: HashSet::new(),
            answered: 0,
        }
    }

    /// The latest release of `source`.
    pub fn latest(&mut self, source: &ReleaseSource) -> Lookup {
        let url = request_url(source);
        let saved = self.cache.get(&url).cloned();
        if let Some(entry) = saved.as_ref().filter(|e| self.is_fresh(e)) {
            return found(entry.latest.clone());
        }
        if self.mode == Mode::Cached {
            return Lookup {
                latest: saved.map(|e| e.latest),
                problem: Some(Problem::NotChecked),
            };
        }
        let host = source.host();
        if self.blocked.contains(&host) {
            return failed(saved, Problem::RateLimited);
        }
        let etag = saved.as_ref().and_then(|e| e.etag.as_deref());
        match fetch(self.client, source, etag) {
            Ok(fetched) => self.accept(&url, fetched, saved),
            Err(problem) => {
                if problem == Problem::RateLimited {
                    self.blocked.insert(host);
                }
                failed(saved, problem)
            }
        }
    }

    /// Whether the saved answer is good enough for this run to use without asking.
    fn is_fresh(&self, entry: &Entry) -> bool {
        match self.mode {
            Mode::Cached => true,
            Mode::Due => self.now.saturating_sub(entry.checked_at) < CACHE_TTL_SECS,
            Mode::Force => false,
        }
    }

    /// Keeps what a source answered and returns the release.
    fn accept(&mut self, url: &str, fetched: Fetched, saved: Option<Entry>) -> Lookup {
        match (fetched, saved) {
            (Fetched::Fresh { latest, etag }, _) => {
                let entry = Entry {
                    checked_at: self.now,
                    etag,
                    latest: *latest,
                };
                self.answered += 1;
                let release = entry.latest.clone();
                self.cache.put(url, entry);
                found(release)
            }
            (Fetched::NotModified, Some(entry)) => {
                self.cache.touch(url, self.now);
                self.answered += 1;
                found(entry.latest)
            }
            (Fetched::NotModified, None) => failed(None, Problem::BadResponse),
        }
    }

    /// Closes the run: remembers it as a whole check when at least one source answered, and drops
    /// the answers of sources that are not in `used` (addresses) any more.
    pub fn finish(self, used: &HashSet<String>) {
        if self.mode != Mode::Cached {
            self.cache.retain_used(used);
            if self.answered > 0 {
                self.cache.finish_run(self.now);
            }
        }
    }
}

/// A lookup that found `latest`.
fn found(latest: LatestRelease) -> Lookup {
    Lookup {
        latest: Some(latest),
        problem: None,
    }
}

/// A lookup that failed with `problem`, keeping the saved release when there is one.
fn failed(saved: Option<Entry>, problem: Problem) -> Lookup {
    Lookup {
        latest: saved.map(|e| e.latest),
        problem: Some(problem),
    }
}
