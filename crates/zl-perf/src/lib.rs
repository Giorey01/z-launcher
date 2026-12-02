//! Performance recording (RF-91..93, `docs/spec/perf.md`): the logic of the Performance Pod,
//! with no I/O and no Android API.
//!
//! The app reads text (SurfaceFlinger's `--latency` and layer list, `/proc/stat`,
//! `/proc/meminfo`, `cpufreq`, `kgsl` and thermal files) and the numbers Android gives; this
//! crate parses them, counts each frame once across readings that overlap, keeps the series,
//! computes the statistics (mean frame rate, 1% and 0.1% low as percentiles of the frame times,
//! peaks, comparison) and stores the series as a small compressed blob.
//!
//! Every value is optional and a missing one is never a zero. Failures are codes
//! ([`PerfError::code`]), never sentences.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

mod codec;
mod cpu;
mod error;
mod frames;
mod gpu;
mod graph;
mod hitch;
mod latency;
mod layers;
mod memory;
mod model;
mod recent;
mod record;
mod stats;
mod thermal;
mod tracker;
mod varint;

pub use codec::{decode, encode};
pub use cpu::{cpu_load, parse_freq_mhz, parse_proc_stat, CoreTimes, CpuLoad, CpuTimes};
pub use error::PerfError;
pub use frames::{fps_of_us, percentile_rank, FrameHistogram, FrameTimes, FrameWindow};
pub use gpu::{parse_gpu_freq_mhz, parse_gpu_load_pm};
pub use graph::{graph_points, GraphPoint};
pub use hitch::{is_hitch, HitchDetector};
pub use latency::{parse_latency, LatencyReading, RING_FULL_MIN_ROWS, RING_ROWS};
pub use layers::pick_layer;
pub use memory::{parse_meminfo, Memory};
pub use model::{Metric, Sample, Series};
pub use recent::RecentFrames;
pub use record::{RawReading, Recorded, Recorder};
pub use stats::{
    compare, run_stats, Comparison, Delta, FrameStat, FrameStats, MetricDelta, MetricStats,
    RunStats,
};
pub use thermal::{parse_temp_dc, pick_temps, Temps, ZoneText};
pub use tracker::{FrameEvent, FrameTracker, Ingested};

/// The nearest valid sampling interval to `ms` (`zl-config`): the nearest of the choices, the
/// slower one when two are equally near.
pub fn clamp_interval_ms(ms: u32) -> u32 {
    zl_config::perf::SAMPLE_INTERVAL_CHOICES_MS
        .into_iter()
        .min_by_key(|&c| (c.abs_diff(ms), std::cmp::Reverse(c)))
        .unwrap_or(zl_config::perf::SAMPLE_INTERVAL_DEFAULT_MS)
}
