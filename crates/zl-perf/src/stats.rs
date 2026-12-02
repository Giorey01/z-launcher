//! Statistics of a run and the comparison of two runs (`docs/spec/perf.md` §5).
//!
//! The frame statistics come from the histogram of the whole run, so they are exact; the other
//! metrics are summarised over the samples that have them, and an absent value never counts.

use zl_config::perf as cfg;

use crate::frames::fps_of_us;
use crate::model::{Metric, Series};

/// The frame statistics of a run. Each is absent when the run has no frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameStats {
    /// Frames counted.
    pub frames: u64,
    /// `1000 / mean frame time in ms`.
    pub fps_avg: Option<f64>,
    /// Frame rate of the 1% low (percentile of the times, from the slowest).
    pub fps_low1: Option<f64>,
    /// Frame rate of the 0.1% low.
    pub fps_low01: Option<f64>,
    /// The lowest of the windows' mean frame rates.
    pub fps_min: Option<f64>,
    /// The highest of the windows' mean frame rates.
    pub fps_max: Option<f64>,
    /// Mean frame time, milliseconds.
    pub frame_time_avg_ms: Option<f64>,
    /// Slowest frame time, milliseconds.
    pub frame_time_max_ms: Option<f64>,
    /// Times frames were lost between two readings.
    pub lost_gaps: u32,
    /// Frames left out because they were pauses.
    pub ignored_frames: u32,
    /// Frames that were hitches (`docs/spec/perf.md` §5.1); absent when the run has no frames.
    pub hitches: Option<u32>,
}

/// Summary of one metric over the samples that have it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricStats {
    /// The metric.
    pub metric: Metric,
    /// Samples that have a value.
    pub count: u32,
    /// Arithmetic mean.
    pub mean: f64,
    /// Lowest value.
    pub min: f64,
    /// Highest value.
    pub max: f64,
}

/// Everything a run adds up to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunStats {
    /// Time of the last sample, milliseconds.
    pub duration_ms: u32,
    /// Samples.
    pub samples: u32,
    /// The frame statistics.
    pub frames: FrameStats,
    /// The other metrics that have at least one value, in [`Metric::ALL`] order.
    pub metrics: Vec<MetricStats>,
}

impl RunStats {
    /// The summary of `metric`, `None` when no sample had it.
    pub fn metric(&self, metric: Metric) -> Option<&MetricStats> {
        self.metrics.iter().find(|m| m.metric == metric)
    }
}

/// The frame statistics of `series`.
fn frame_stats(series: &Series) -> FrameStats {
    let h = &series.histogram;
    let total = h.total();
    let fps_of = |time: Option<u32>| time.and_then(|t| fps_of_us(u64::from(t)));
    let windows: Vec<f64> = series
        .samples
        .iter()
        .filter_map(|s| s.value(Metric::Fps))
        .collect();
    let (fps_min, fps_max) = windows.iter().fold((None, None), |(lo, hi), &f| {
        (
            Some(lo.map_or(f, |l: f64| l.min(f))),
            Some(hi.map_or(f, |h: f64| h.max(f))),
        )
    });
    FrameStats {
        frames: total,
        fps_avg: (total > 0).then(|| total as f64 * 1_000_000.0 / h.sum_us().max(1) as f64),
        fps_low1: fps_of(h.percentile_us(cfg::LOW_1_PERMILLE)),
        fps_low01: fps_of(h.percentile_us(cfg::LOW_01_PERMILLE)),
        fps_min,
        fps_max,
        frame_time_avg_ms: (total > 0).then(|| h.sum_us() as f64 / total as f64 / 1000.0),
        frame_time_max_ms: h.max_us().map(|t| f64::from(t) / 1000.0),
        lost_gaps: series.lost_gaps,
        ignored_frames: series.ignored_frames,
        hitches: (total > 0).then_some(series.hitches),
    }
}

/// The summary of one metric, `None` when no sample has it.
fn metric_stats(series: &Series, metric: Metric) -> Option<MetricStats> {
    let mut values = series.samples.iter().filter_map(|s| s.value(metric));
    let first = values.next()?;
    let (mut count, mut sum, mut min, mut max) = (1u32, first, first, first);
    for v in values {
        count += 1;
        sum += v;
        min = min.min(v);
        max = max.max(v);
    }
    Some(MetricStats {
        metric,
        count,
        mean: sum / f64::from(count),
        min,
        max,
    })
}

/// The statistics of a whole run.
pub fn run_stats(series: &Series) -> RunStats {
    RunStats {
        duration_ms: series.duration_ms(),
        samples: u32::try_from(series.samples.len()).unwrap_or(u32::MAX),
        frames: frame_stats(series),
        metrics: Metric::ALL
            .into_iter()
            .filter(|m| !m.is_frame())
            .filter_map(|m| metric_stats(series, m))
            .collect(),
    }
}

/// One statistic in two runs.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Delta {
    /// The value in the first run.
    pub a: Option<f64>,
    /// The value in the second run.
    pub b: Option<f64>,
    /// `b - a`, when both exist.
    pub diff: Option<f64>,
    /// The difference as a percentage of `a`, when both exist and `a` is not zero.
    pub diff_pct: Option<f64>,
}

impl Delta {
    /// The change from `a` to `b`.
    pub fn of(a: Option<f64>, b: Option<f64>) -> Delta {
        let diff = a.zip(b).map(|(a, b)| b - a);
        let diff_pct = a
            .zip(diff)
            .and_then(|(a, d)| (a != 0.0).then(|| d / a.abs() * 100.0));
        Delta {
            a,
            b,
            diff,
            diff_pct,
        }
    }
}

/// A frame statistic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameStat {
    /// Mean frame rate.
    FpsAvg,
    /// 1% low frame rate.
    FpsLow1,
    /// 0.1% low frame rate.
    FpsLow01,
    /// Lowest window frame rate.
    FpsMin,
    /// Highest window frame rate.
    FpsMax,
    /// Mean frame time.
    FrameTimeAvgMs,
    /// Slowest frame time.
    FrameTimeMaxMs,
    /// Hitches counted.
    Hitches,
}

/// The change of a metric's summary between two runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricDelta {
    /// The metric.
    pub metric: Metric,
    /// Change of the mean.
    pub mean: Delta,
    /// Change of the lowest value.
    pub min: Delta,
    /// Change of the highest value.
    pub max: Delta,
}

/// Two runs side by side: `a` is the reference, `b` the one compared with it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    /// The frame statistics, in the order of [`FrameStat`].
    pub frames: Vec<(FrameStat, Delta)>,
    /// The metrics either run has.
    pub metrics: Vec<MetricDelta>,
}

/// Every frame statistic of `s`, keyed.
fn frame_values(s: &FrameStats) -> [(FrameStat, Option<f64>); 8] {
    [
        (FrameStat::FpsAvg, s.fps_avg),
        (FrameStat::FpsLow1, s.fps_low1),
        (FrameStat::FpsLow01, s.fps_low01),
        (FrameStat::FpsMin, s.fps_min),
        (FrameStat::FpsMax, s.fps_max),
        (FrameStat::FrameTimeAvgMs, s.frame_time_avg_ms),
        (FrameStat::FrameTimeMaxMs, s.frame_time_max_ms),
        (FrameStat::Hitches, s.hitches.map(f64::from)),
    ]
}

/// Compares two runs: for each statistic the two values, `b - a` and the percentage of `a`.
pub fn compare(a: &RunStats, b: &RunStats) -> Comparison {
    let frames = frame_values(&a.frames)
        .into_iter()
        .zip(frame_values(&b.frames))
        .map(|((stat, x), (_, y))| (stat, Delta::of(x, y)))
        .collect();
    let metrics = Metric::ALL
        .into_iter()
        .filter(|m| !m.is_frame())
        .filter_map(|m| {
            let (x, y) = (a.metric(m), b.metric(m));
            if x.is_none() && y.is_none() {
                return None;
            }
            Some(MetricDelta {
                metric: m,
                mean: Delta::of(x.map(|s| s.mean), y.map(|s| s.mean)),
                min: Delta::of(x.map(|s| s.min), y.map(|s| s.min)),
                max: Delta::of(x.map(|s| s.max), y.map(|s| s.max)),
            })
        })
        .collect();
    Comparison { frames, metrics }
}
