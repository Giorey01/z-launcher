//! Frame times and their percentiles (`docs/spec/perf.md` §5): the times of one window, the
//! histogram of a whole run and the rule that picks the "1% low" and "0.1% low".
//!
//! Times are whole microseconds. A percentile is taken **from the slowest frame**: with `N`
//! times and `p` in per mille the rank is `max(1, ceil(N * p / 1000))`, computed with integers,
//! and the value is the time at that rank (rank 1 is the slowest). The frame rate of a time is
//! `1_000_000 / time_us`.

use std::collections::BTreeMap;

/// The rank (1 is the slowest) of the percentile `permille` among `count` times; 0 when there
/// are none. With 100 times or fewer the 1% rank is 1; with 1000 or fewer so is the 0.1% rank.
pub fn percentile_rank(count: u64, permille: u32) -> u64 {
    if count == 0 {
        return 0;
    }
    let scaled = count.saturating_mul(u64::from(permille));
    scaled.div_ceil(1000).max(1).min(count)
}

/// Frames per second of a frame time in microseconds, `None` for a time of zero.
pub fn fps_of_us(time_us: u64) -> Option<f64> {
    (time_us > 0).then(|| 1_000_000.0 / time_us as f64)
}

/// The statistics of the frames of one window, as stored with its sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameWindow {
    /// Frames whose time was counted.
    pub frames: u32,
    /// Sum of their times, microseconds.
    pub sum_us: u64,
    /// The slowest time, microseconds.
    pub max_us: u32,
    /// The 1% low time of the window (the time at the 1% rank), microseconds.
    pub low1_us: u32,
    /// How many of the frames were hitches (`docs/spec/perf.md` §5.1).
    pub hitches: u32,
}

impl FrameWindow {
    /// Mean frame rate of the window: `1000 / mean time in ms`, not the mean of the rates.
    pub fn fps(&self) -> Option<f64> {
        if self.frames == 0 {
            return None;
        }
        Some(f64::from(self.frames) * 1_000_000.0 / self.sum_us.max(1) as f64)
    }

    /// Joins two windows: counts and sums add, the slowest stays the slowest, and the 1% low of
    /// the joined window is the worse of the two (an upper bound; exact values come from the
    /// histogram of the run).
    pub fn merged(&self, other: &FrameWindow) -> FrameWindow {
        FrameWindow {
            frames: self.frames.saturating_add(other.frames),
            sum_us: self.sum_us.saturating_add(other.sum_us),
            max_us: self.max_us.max(other.max_us),
            low1_us: self.low1_us.max(other.low1_us),
            hitches: self.hitches.saturating_add(other.hitches),
        }
    }
}

/// The frame times (microseconds) one window brings in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameTimes(pub Vec<u32>);

impl FrameTimes {
    /// The window statistics of these times, `None` when there are none.
    pub fn window(&self, low_permille: u32) -> Option<FrameWindow> {
        let slowest = self.0.iter().copied().max()?;
        let mut sorted = self.0.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        let rank = percentile_rank(sorted.len() as u64, low_permille);
        let low = sorted[usize::try_from(rank.saturating_sub(1)).unwrap_or(0)];
        Some(FrameWindow {
            frames: u32::try_from(sorted.len()).unwrap_or(u32::MAX),
            sum_us: sorted.iter().map(|&t| u64::from(t)).sum(),
            max_us: slowest,
            low1_us: low,
            hitches: 0,
        })
    }
}

/// How many frames had each time in a run, at microsecond resolution: the whole run's percentiles
/// without keeping every frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameHistogram {
    /// Frames per time, ordered by time.
    bins: BTreeMap<u32, u64>,
    /// Total frames.
    total: u64,
}

impl FrameHistogram {
    /// Counts one time.
    pub fn add(&mut self, time_us: u32) {
        self.add_many(time_us, 1);
    }

    /// Counts `count` frames of one time.
    pub fn add_many(&mut self, time_us: u32, count: u64) {
        if count == 0 {
            return;
        }
        *self.bins.entry(time_us).or_insert(0) += count;
        self.total += count;
    }

    /// Counts every time of a window.
    pub fn add_all(&mut self, times: &FrameTimes) {
        for &t in &times.0 {
            self.add(t);
        }
    }

    /// Frames counted.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Whether no frame was counted.
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }

    /// Sum of all times, microseconds.
    pub fn sum_us(&self) -> u64 {
        self.bins.iter().map(|(&t, &n)| u64::from(t) * n).sum()
    }

    /// The slowest time.
    pub fn max_us(&self) -> Option<u32> {
        self.bins.keys().next_back().copied()
    }

    /// The fastest time.
    pub fn min_us(&self) -> Option<u32> {
        self.bins.keys().next().copied()
    }

    /// The bins `(time, frames)` in increasing time.
    pub fn bins(&self) -> impl Iterator<Item = (u32, u64)> + '_ {
        self.bins.iter().map(|(&t, &n)| (t, n))
    }

    /// The time at the percentile `permille` counted from the slowest frame.
    pub fn percentile_us(&self, permille: u32) -> Option<u32> {
        let rank = percentile_rank(self.total, permille);
        if rank == 0 {
            return None;
        }
        let mut seen = 0u64;
        for (&time, &n) in self.bins.iter().rev() {
            seen += n;
            if seen >= rank {
                return Some(time);
            }
        }
        None
    }
}
