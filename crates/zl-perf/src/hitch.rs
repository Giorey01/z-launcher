//! What a "hitch" (a frame that stutters) is (`docs/spec/perf.md` §5.1).
//!
//! A frame is a hitch when it took more than `HITCH_FACTOR_PERCENT` percent of the median of the
//! frames just before it **and** at least `HITCH_MIN_MS` milliseconds. The median follows a change
//! of rhythm (a game that settles at 30 fps has no hitches), and the floor keeps a high refresh
//! rate from calling a few milliseconds a stutter. Before `HITCH_MIN_HISTORY` frames are known
//! nothing is judged. All three are in `zl-config`.

use std::collections::VecDeque;

use zl_config::perf as cfg;

/// Whether a frame of `time_us` is a hitch among frames whose median is `median_us`.
pub fn is_hitch(time_us: u32, median_us: u32) -> bool {
    u64::from(time_us) >= u64::from(cfg::HITCH_MIN_MS) * 1000
        && u64::from(time_us) * 100 > u64::from(median_us) * u64::from(cfg::HITCH_FACTOR_PERCENT)
}

/// Judges frames one after the other against the ones before them.
#[derive(Debug, Clone, Default)]
pub struct HitchDetector {
    /// The latest frame times, oldest first, at most `HITCH_MEDIAN_FRAMES`.
    window: VecDeque<u32>,
}

impl HitchDetector {
    /// A detector that knows no frame.
    pub fn new() -> HitchDetector {
        HitchDetector::default()
    }

    /// Forgets the frames seen (a new layer or a clock that went back).
    pub fn clear(&mut self) {
        self.window.clear();
    }

    /// The median of the frames known, `None` while there are fewer than the history needs.
    fn median_us(&self) -> Option<u32> {
        if self.window.len() < cfg::HITCH_MIN_HISTORY {
            return None;
        }
        let mut buf = [0u32; cfg::HITCH_MEDIAN_FRAMES];
        let known = &mut buf[..self.window.len()];
        for (slot, &t) in known.iter_mut().zip(&self.window) {
            *slot = t;
        }
        known.sort_unstable();
        Some(known[known.len() / 2])
    }

    /// Judges a frame of `time_us` against the frames before it, then remembers it.
    pub fn check(&mut self, time_us: u32) -> bool {
        let hitch = self.median_us().is_some_and(|m| is_hitch(time_us, m));
        if self.window.len() == cfg::HITCH_MEDIAN_FRAMES {
            self.window.pop_front();
        }
        self.window.push_back(time_us);
        hitch
    }
}
