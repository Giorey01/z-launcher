//! The types of the performance service (`docs/spec/perf.md`): what the app starts, pushes and
//! asks for, and what it gets back. The numbers the statistics and graphs are made of are the
//! types of `zl-perf`, re-exported from the crate root.

use zl_db::PerfRunRow;
use zl_perf::{Delta, FrameStat, GraphPoint, Metric, MetricDelta, Series};

/// How a recording or a live view starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerfStart {
    /// The game, required to record.
    pub game_id: Option<i64>,
    /// Sampling interval the app uses, milliseconds; brought to the nearest valid choice.
    pub interval_ms: u32,
    /// Whether Shizuku is giving the frame and GPU data.
    pub shizuku: bool,
    /// Start, Unix seconds.
    pub started_at: i64,
    /// Store the series (a recording) or only keep a window in memory (the live overlay).
    pub record: bool,
}

/// A value of a metric in its natural unit (`zl_perf::Metric`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerfValue {
    /// Which metric.
    pub metric: Metric,
    /// Its value.
    pub value: f64,
}

/// The values of one reading, for the live view.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfLive {
    /// Milliseconds since the start.
    pub t_ms: u32,
    /// The metrics the reading has; the others are absent, not zero.
    pub values: Vec<PerfValue>,
    /// Codes of what could not be read or was unusual in this reading.
    pub issues: Vec<String>,
    /// Hitches among the frames of this reading; absent when it had no frames.
    pub hitches: Option<u32>,
    /// Hitches since the run started.
    pub hitches_total: u32,
}

/// The individual frame times of the live view, newest last, for the stutter graph. Kept in memory
/// only (`docs/spec/perf.md` §4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerfRecentFrames {
    /// Refresh period of the display, microseconds; absent until a reading gave it.
    pub refresh_us: Option<u32>,
    /// Frame times, microseconds, oldest first (at most `RECENT_FRAMES`).
    pub times_us: Vec<u32>,
    /// For each time, whether it was a hitch (`docs/spec/perf.md` §5.1).
    pub hitch_flags: Vec<bool>,
    /// The 1% low frame time of these frames, microseconds; absent while there are too few.
    pub low1_us: Option<u32>,
}

/// What pushing a block of readings did.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfPush {
    /// Readings added to the run.
    pub accepted: u32,
    /// The last reading added, as the live view shows it.
    pub last: Option<PerfLive>,
    /// Codes met in the block, without repeats.
    pub issues: Vec<String>,
    /// The run reached its longest duration or most samples and took no more: close it.
    pub full: bool,
}

/// A recording as listed.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfRunInfo {
    /// Identifier of the recording.
    pub id: i64,
    /// The game.
    pub game_id: i64,
    /// The play session it belongs to, if one was found.
    pub session_id: Option<i64>,
    /// Start, Unix seconds.
    pub started_at: i64,
    /// End (or the last checkpoint), Unix seconds.
    pub ended_at: i64,
    /// Sampling interval, milliseconds.
    pub interval_ms: u32,
    /// Whether Shizuku gave the frame data.
    pub shizuku: bool,
    /// Closed normally; false for one that was interrupted.
    pub complete: bool,
    /// Samples recorded.
    pub samples: u32,
    /// Frames counted.
    pub frames: u64,
    /// Mean frame rate.
    pub fps_avg: Option<f64>,
    /// 1% low frame rate.
    pub fps_low1: Option<f64>,
    /// 0.1% low frame rate.
    pub fps_low01: Option<f64>,
    /// Slowest frame, milliseconds.
    pub frame_time_max_ms: Option<f64>,
    /// Mean power drawn, mW.
    pub power_avg_mw: Option<f64>,
    /// Highest temperature seen, degrees Celsius.
    pub temp_max_c: Option<f64>,
    /// Mean CPU load, percent.
    pub cpu_load_avg_pct: Option<f64>,
    /// Mean GPU load, percent.
    pub gpu_load_avg_pct: Option<f64>,
    /// Frames that stuttered; absent for a recording without frame data.
    pub hitches: Option<u32>,
}

impl From<PerfRunRow> for PerfRunInfo {
    /// The listed fields of a stored row.
    fn from(r: PerfRunRow) -> Self {
        PerfRunInfo {
            id: r.id,
            game_id: r.game_id,
            session_id: r.session_id,
            started_at: r.started_at,
            ended_at: r.ended_at,
            interval_ms: u32::try_from(r.interval_ms).unwrap_or(0),
            shizuku: r.shizuku,
            complete: r.complete,
            samples: u32::try_from(r.samples).unwrap_or(0),
            frames: u64::try_from(r.frames).unwrap_or(0),
            fps_avg: r.fps_avg,
            fps_low1: r.fps_low1,
            fps_low01: r.fps_low01,
            frame_time_max_ms: r.frame_time_max_ms,
            power_avg_mw: r.power_avg_mw,
            temp_max_c: r.temp_max_c,
            cpu_load_avg_pct: r.cpu_load_avg_pct,
            gpu_load_avg_pct: r.gpu_load_avg_pct,
            hitches: r.hitches.and_then(|h| u32::try_from(h).ok()),
        }
    }
}

/// A series reduced to the points of a graph.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfSeries {
    /// Sampling interval, milliseconds.
    pub interval_ms: u32,
    /// Time of the last sample, milliseconds.
    pub duration_ms: u32,
    /// The metric of each position of a point's `values`.
    pub metrics: Vec<Metric>,
    /// The points, in time order.
    pub points: Vec<GraphPoint>,
}

/// One frame statistic in two runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerfFrameDelta {
    /// The statistic.
    pub stat: FrameStat,
    /// Its values and difference.
    pub delta: Delta,
}

/// Two recordings side by side: `b - a` for each statistic.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfComparison {
    /// The frame statistics.
    pub frames: Vec<PerfFrameDelta>,
    /// The other metrics either run has.
    pub metrics: Vec<MetricDelta>,
}

/// The points of a graph for `series`, at most `max_points`.
pub(crate) fn series_view(series: &Series, interval_ms: u32, max_points: usize) -> PerfSeries {
    PerfSeries {
        interval_ms,
        duration_ms: series.duration_ms(),
        metrics: Metric::ALL.to_vec(),
        points: zl_perf::graph_points(&series.samples, max_points),
    }
}

/// How the app paces its sampling: the numbers of `zl-config`, handed over so the Kotlin side
/// has no tunables of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerfSamplerPlan {
    /// Readings per block to the core while nobody watches the live view.
    pub block_readings: u32,
    /// Longest a block is held back, milliseconds.
    pub block_max_ms: u32,
    /// Readings per block while the live view is watched.
    pub live_block_readings: u32,
    /// Most thermal zones read at each reading.
    pub max_thermal_zones: u32,
    /// Readings without frames before the layer list is asked again.
    pub layer_gone_after: u32,
    /// First wait, in readings, before asking the layer list again when no layer was found.
    pub layer_retry_min: u32,
    /// Longest wait between two asks, in readings.
    pub layer_retry_max: u32,
}
