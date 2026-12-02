//! The last individual frame times, for the live stutter graph (`docs/spec/perf.md` §4.1).
//!
//! A ring of at most `RECENT_FRAMES` frames (`zl-config`), each with its hitch flag, and the
//! refresh period of the display. It lives only in memory, next to the tracker that feeds it:
//! nothing here is stored.

use std::collections::VecDeque;

use zl_config::perf as cfg;

use crate::frames::percentile_rank;

/// The newest frames of the layer being read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentFrames {
    /// `(time in microseconds, hitch)`, oldest first.
    frames: VecDeque<(u32, bool)>,
    /// Refresh period of the display, microseconds, from the first line of `--latency`.
    refresh_us: Option<u32>,
}

impl RecentFrames {
    /// Adds a frame, dropping the oldest when the ring is full.
    pub fn push(&mut self, time_us: u32, hitch: bool) {
        if self.frames.len() == cfg::RECENT_FRAMES {
            self.frames.pop_front();
        }
        self.frames.push_back((time_us, hitch));
    }

    /// Forgets the frames (the refresh period stays: it belongs to the display).
    pub fn clear(&mut self) {
        self.frames.clear();
    }

    /// Notes the refresh period of the display, nanoseconds; a value that is not positive leaves
    /// the previous one.
    pub fn set_refresh_ns(&mut self, period_ns: i64) {
        if period_ns > 0 {
            self.refresh_us = u32::try_from((period_ns + 500) / 1000).ok();
        }
    }

    /// Frames in the ring.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// Whether the ring holds no frame.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Frame times, microseconds, oldest first.
    pub fn times_us(&self) -> Vec<u32> {
        self.frames.iter().map(|&(t, _)| t).collect()
    }

    /// For each frame of [`times_us`](Self::times_us), whether it is a hitch.
    pub fn hitch_flags(&self) -> Vec<bool> {
        self.frames.iter().map(|&(_, h)| h).collect()
    }

    /// The 1% low of the ring: the frame time at the 1% rank counted from the slowest (the same
    /// rule as the statistics of a run, `docs/spec/perf.md` §5), microseconds. Absent while the
    /// ring holds fewer than `RECENT_LOW_MIN_FRAMES` frames.
    pub fn low1_us(&self) -> Option<u32> {
        if self.frames.len() < cfg::RECENT_LOW_MIN_FRAMES {
            return None;
        }
        let mut times = self.times_us();
        times.sort_unstable_by(|a, b| b.cmp(a));
        let rank = percentile_rank(times.len() as u64, cfg::LOW_1_PERMILLE);
        times
            .get(usize::try_from(rank).ok()?.checked_sub(1)?)
            .copied()
    }

    /// Refresh period of the display, microseconds, when a reading gave it.
    pub fn refresh_us(&self) -> Option<u32> {
        self.refresh_us
    }
}
