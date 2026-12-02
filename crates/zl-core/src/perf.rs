//! The Performance Pod's service (RF-91..93, `docs/spec/perf.md`): recordings of a game's frame
//! rate, loads, temperatures and power, kept as compressed series.
//!
//! The app reads the system and pushes **blocks** of readings. A recording lives in memory (a
//! `zl_perf::Recorder`); nothing is written per sample. The series is saved at a checkpoint every
//! `CHECKPOINT_SECS` and at the close, when the summary is stored, the oldest recordings of the
//! game beyond `KEEP_RUNS_PER_GAME` are pruned and the recording is linked to the play session it
//! was made in. A live view (not recorded) keeps only a window of recent samples.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use zl_config::perf as cfg;
use zl_db::{NewPerfRun, PerfRunRow, PerfSave, SessionRow};
use zl_perf::{
    compare, decode, encode, run_stats, Metric, PerfError, RawReading, Recorded, Recorder,
    RunStats, Series,
};

use crate::error::CoreError;
use crate::perf_types::{
    series_view, PerfComparison, PerfFrameDelta, PerfLive, PerfPush, PerfRecentFrames, PerfRunInfo,
    PerfSamplerPlan, PerfSeries, PerfStart, PerfValue,
};
use crate::Service;

/// Setting key of the sampling interval the user chose.
const KEY_INTERVAL: &str = "perf_interval_ms";

/// Setting key of the detail level of the overlay the user chose.
const KEY_LEVEL: &str = "perf_level";

/// A recording or live view in progress.
struct Live {
    /// Turns readings into the series.
    recorder: Recorder,
    /// The stored row when this is a recording, `None` for a live view.
    run_id: Option<i64>,
    /// The game of a recording.
    game_id: Option<i64>,
    /// Start, Unix seconds.
    started_at: i64,
    /// Sampling interval, milliseconds.
    interval_ms: u32,
    /// Time of the sample at the last checkpoint, milliseconds.
    last_checkpoint_ms: u32,
}

/// What the service keeps between calls: the recordings in progress, by handle.
pub(crate) struct Runtime {
    /// The recordings and live views in progress.
    runs: Mutex<HashMap<u64, Live>>,
    /// The last handle given out.
    last_handle: AtomicU64,
}

impl Default for Runtime {
    /// Nothing in progress.
    fn default() -> Self {
        Runtime {
            runs: Mutex::new(HashMap::new()),
            last_handle: AtomicU64::new(0),
        }
    }
}

impl Runtime {
    /// Locks the table of runs (a panic in another call does not make it unusable).
    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Live>> {
        self.runs.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl From<PerfError> for CoreError {
    /// The code of the failure.
    fn from(e: PerfError) -> Self {
        CoreError::Perf {
            code: e.code().to_string(),
        }
    }
}

/// The sampling intervals the user can choose, milliseconds, fastest first.
pub fn perf_interval_choices() -> Vec<u32> {
    cfg::SAMPLE_INTERVAL_CHOICES_MS.to_vec()
}

/// The interval used until the user picks one, milliseconds.
pub fn perf_default_interval_ms() -> u32 {
    cfg::SAMPLE_INTERVAL_DEFAULT_MS
}

/// The detail levels of the overlay, 1 (frame rate only) to 4 (everything), lowest first.
pub fn perf_level_choices() -> Vec<u32> {
    (cfg::LEVEL_MIN..=cfg::LEVEL_MAX).collect()
}

/// The level used until the user picks one.
pub fn perf_default_level() -> u32 {
    cfg::LEVEL_DEFAULT
}

/// `level` brought into the range of valid levels.
pub fn perf_clamp_level(level: u32) -> u32 {
    level.clamp(cfg::LEVEL_MIN, cfg::LEVEL_MAX)
}

/// The pacing of the app's sampling, from `zl-config`.
pub fn perf_sampler_plan() -> PerfSamplerPlan {
    PerfSamplerPlan {
        block_readings: cfg::SAMPLER_BLOCK_READINGS,
        block_max_ms: cfg::SAMPLER_BLOCK_MAX_MS,
        live_block_readings: cfg::SAMPLER_LIVE_BLOCK_READINGS,
        max_thermal_zones: cfg::SAMPLER_MAX_THERMAL_ZONES,
        layer_gone_after: cfg::SAMPLER_LAYER_GONE_AFTER,
        layer_retry_min: cfg::SAMPLER_LAYER_RETRY_MIN,
        layer_retry_max: cfg::SAMPLER_LAYER_RETRY_MAX,
    }
}

/// The valid interval nearest to `ms`.
pub fn perf_clamp_interval_ms(ms: u32) -> u32 {
    zl_perf::clamp_interval_ms(ms)
}

/// The layer to read the frames of `package` from, given the output of
/// `dumpsys SurfaceFlinger --list`; the code `layer_not_found` when none is the game's.
pub fn perf_pick_layer(list: &str, package: &str) -> Result<String, CoreError> {
    Ok(zl_perf::pick_layer(list, package)?)
}

/// The values of a reading as the live view shows them.
fn live_of(recorded: &Recorded) -> PerfLive {
    PerfLive {
        t_ms: recorded.sample.t_ms,
        values: Metric::ALL
            .into_iter()
            .filter_map(|metric| {
                let value = recorded.sample.value(metric)?;
                Some(PerfValue { metric, value })
            })
            .collect(),
        issues: recorded.issues.iter().map(|c| (*c).to_string()).collect(),
        hitches: recorded.sample.frames.map(|w| w.hitches),
        hitches_total: recorded.hitches_total,
    }
}

/// The summary columns and the series of a run, ready to store.
fn save_of<'a>(stats: &RunStats, ended_at: i64, complete: bool, data: &'a [u8]) -> PerfSave<'a> {
    let mean = |m: Metric| stats.metric(m).map(|s| s.mean);
    let hottest = [
        Metric::TempBattery,
        Metric::TempCpu,
        Metric::TempGpu,
        Metric::TempSkin,
    ]
    .into_iter()
    .filter_map(|m| stats.metric(m).map(|s| s.max))
    .reduce(f64::max);
    let f = &stats.frames;
    PerfSave {
        ended_at,
        complete,
        samples: i64::from(stats.samples),
        frames: i64::try_from(f.frames).unwrap_or(i64::MAX),
        fps_avg: f.fps_avg,
        fps_low1: f.fps_low1,
        fps_low01: f.fps_low01,
        frame_time_max_ms: f.frame_time_max_ms,
        power_avg_mw: mean(Metric::PowerMw),
        temp_max_c: hottest,
        cpu_load_avg_pct: mean(Metric::CpuLoadPct),
        gpu_load_avg_pct: mean(Metric::GpuLoadPct),
        hitches: f.hitches.map(i64::from),
        data,
    }
}

/// The session whose span is nearest to `t` within the grace, if any; of two equally near, the
/// one that started later.
fn nearest_session(sessions: &[SessionRow], t: i64) -> Option<i64> {
    let distance = |s: &SessionRow| {
        if t < s.started_at {
            s.started_at - t
        } else {
            (t - s.ended_at).max(0)
        }
    };
    sessions
        .iter()
        .filter(|s| distance(s) <= cfg::SESSION_LINK_GRACE_SECS)
        .min_by_key(|s| (distance(s), -s.started_at))
        .map(|s| s.id)
}

impl Service {
    /// Starts a recording (stored) or a live view (in memory). Returns the handle the next calls
    /// use. A recording needs `game_id`; its row exists from now, incomplete.
    pub fn perf_start(&self, start: &PerfStart) -> Result<u64, CoreError> {
        let interval_ms = zl_perf::clamp_interval_ms(start.interval_ms);
        let (run_id, game_id) = if start.record {
            let game_id = start.game_id.ok_or(CoreError::InvalidInput)?;
            self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
            let id = self.db().add_perf_run(&NewPerfRun {
                game_id,
                started_at: start.started_at,
                interval_ms: i64::from(interval_ms),
                shizuku: start.shizuku,
            })?;
            (Some(id), Some(game_id))
        } else {
            (None, start.game_id)
        };
        let handle = self.perf.last_handle.fetch_add(1, Ordering::Relaxed) + 1;
        self.perf.lock().insert(
            handle,
            Live {
                recorder: Recorder::new(),
                run_id,
                game_id,
                started_at: start.started_at,
                interval_ms,
                last_checkpoint_ms: 0,
            },
        );
        Ok(handle)
    }

    /// Adds a block of readings to a run, in order. A block over `MAX_READINGS_PER_BLOCK` is
    /// refused. When the run is full the readings before that point are kept and `full` is set.
    pub fn perf_push(&self, handle: u64, readings: &[RawReading]) -> Result<PerfPush, CoreError> {
        if readings.len() > cfg::MAX_READINGS_PER_BLOCK {
            return Err(CoreError::InvalidInput);
        }
        let mut runs = self.perf.lock();
        let live = runs.get_mut(&handle).ok_or(CoreError::NotFound)?;
        let mut push = PerfPush {
            accepted: 0,
            last: None,
            issues: Vec::new(),
            full: false,
        };
        for reading in readings {
            match live.recorder.push(reading) {
                Ok(recorded) => add_to_push(&mut push, &recorded),
                Err(PerfError::RunFull) => {
                    push.full = true;
                    break;
                }
                Err(other) => return Err(other.into()),
            }
        }
        if live.run_id.is_none() {
            live.recorder.keep_last_samples(cfg::LIVE_WINDOW_SAMPLES);
        } else if push.full || checkpoint_due(live) {
            self.write_run(live, None)?;
        }
        Ok(push)
    }

    /// Writes the series so far (a checkpoint), or closes the run when `closed_at` is given.
    fn write_run(&self, live: &mut Live, closed_at: Option<i64>) -> Result<bool, CoreError> {
        let Some(id) = live.run_id else {
            return Ok(false);
        };
        let series = live.recorder.series();
        let data = encode(series)?;
        let stats = run_stats(series);
        let seen = live.started_at + i64::from(series.duration_ms() / 1000);
        let save = save_of(
            &stats,
            closed_at.unwrap_or(seen),
            closed_at.is_some(),
            &data,
        );
        live.last_checkpoint_ms = series.duration_ms();
        Ok(self.db().save_perf_run(id, &save)?)
    }

    /// The latest individual frame times of a run in progress, with the refresh period of the
    /// display: what the stutter graph draws. Empty before the first frames are counted and after
    /// the layer changes.
    pub fn perf_recent_frames(&self, handle: u64) -> Result<PerfRecentFrames, CoreError> {
        let runs = self.perf.lock();
        let live = runs.get(&handle).ok_or(CoreError::NotFound)?;
        let recent = live.recorder.recent_frames();
        Ok(PerfRecentFrames {
            refresh_us: recent.refresh_us(),
            times_us: recent.times_us(),
            hitch_flags: recent.hitch_flags(),
            low1_us: recent.low1_us(),
        })
    }

    /// The graph of the recent past of a run in progress, at most `max_points` points.
    pub fn perf_recent(&self, handle: u64, max_points: u32) -> Result<PerfSeries, CoreError> {
        let runs = self.perf.lock();
        let live = runs.get(&handle).ok_or(CoreError::NotFound)?;
        let limit = (max_points as usize).clamp(1, cfg::MAX_GRAPH_POINTS);
        Ok(series_view(live.recorder.series(), live.interval_ms, limit))
    }

    /// Ends a run at `ended_at` (Unix seconds). A recording is saved complete, pruned to the newest
    /// `KEEP_RUNS_PER_GAME` of its game and linked to its play session, and returned; a live view,
    /// and a recording that got no sample (it is deleted), give `None`.
    pub fn perf_stop(&self, handle: u64, ended_at: i64) -> Result<Option<PerfRunInfo>, CoreError> {
        let mut live = self
            .perf
            .lock()
            .remove(&handle)
            .ok_or(CoreError::NotFound)?;
        let (Some(id), Some(game_id)) = (live.run_id, live.game_id) else {
            return Ok(None);
        };
        if live.recorder.series().samples.is_empty() {
            self.db().delete_perf_run(id)?;
            return Ok(None);
        }
        self.write_run(&mut live, Some(ended_at))?;
        self.db()
            .prune_perf_runs(game_id, cfg::KEEP_RUNS_PER_GAME)?;
        Ok(self.perf_runs(game_id)?.into_iter().find(|r| r.id == id))
    }

    /// The recordings of a game, newest first. A recording not yet linked to a play session is
    /// linked now if a session of the game is near its start.
    pub fn perf_runs(&self, game_id: i64) -> Result<Vec<PerfRunInfo>, CoreError> {
        let mut rows = self.db().game_perf_runs(game_id)?;
        if rows.iter().any(|r| r.session_id.is_none()) {
            let sessions = self.db().game_sessions(game_id)?;
            for row in rows.iter_mut().filter(|r| r.session_id.is_none()) {
                row.session_id = nearest_session(&sessions, row.started_at);
                if row.session_id.is_some() {
                    self.db().set_perf_run_session(row.id, row.session_id)?;
                }
            }
        }
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// The row and series of a stored recording. A recording with nothing saved yet is an empty
    /// series.
    fn perf_series_of(&self, run_id: i64) -> Result<(PerfRunRow, Series), CoreError> {
        let row = self.db().perf_run(run_id)?.ok_or(CoreError::NotFound)?;
        let data = self.db().perf_run_data(run_id)?.unwrap_or_default();
        let series = if data.is_empty() {
            Series::default()
        } else {
            decode(&data)?
        };
        Ok((row, series))
    }

    /// The statistics of a recording: frame rate, 1% and 0.1% low, peaks and means.
    pub fn perf_run_stats(&self, run_id: i64) -> Result<RunStats, CoreError> {
        Ok(run_stats(&self.perf_series_of(run_id)?.1))
    }

    /// The curve of a recording reduced to at most `max_points` points for a graph.
    pub fn perf_run_series(&self, run_id: i64, max_points: u32) -> Result<PerfSeries, CoreError> {
        let (row, series) = self.perf_series_of(run_id)?;
        let limit = (max_points as usize).clamp(1, cfg::MAX_GRAPH_POINTS);
        let interval = u32::try_from(row.interval_ms).unwrap_or(0);
        Ok(series_view(&series, interval, limit))
    }

    /// Two recordings side by side: for each statistic the value in each, `b - a` and its share
    /// of `a`.
    pub fn perf_compare(&self, a: i64, b: i64) -> Result<PerfComparison, CoreError> {
        let first = run_stats(&self.perf_series_of(a)?.1);
        let second = run_stats(&self.perf_series_of(b)?.1);
        let c = compare(&first, &second);
        Ok(PerfComparison {
            frames: c
                .frames
                .into_iter()
                .map(|(stat, delta)| PerfFrameDelta { stat, delta })
                .collect(),
            metrics: c.metrics,
        })
    }

    /// Deletes a recording.
    pub fn perf_delete_run(&self, run_id: i64) -> Result<(), CoreError> {
        if !self.db().delete_perf_run(run_id)? {
            return Err(CoreError::NotFound);
        }
        Ok(())
    }

    /// Whether a game is recorded every time it runs.
    pub fn perf_game_always(&self, game_id: i64) -> Result<bool, CoreError> {
        Ok(self.db().perf_game_always(game_id)?)
    }

    /// Records a game every time it runs, or stops doing so.
    pub fn set_perf_game_always(&self, game_id: i64, always: bool) -> Result<(), CoreError> {
        self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
        Ok(self.db().set_perf_game_always(game_id, always)?)
    }

    /// The games recorded every time they run.
    pub fn perf_always_games(&self) -> Result<Vec<i64>, CoreError> {
        Ok(self.db().perf_always_games()?)
    }

    /// The sampling interval the user chose, ms; the default until one is chosen. A stored value
    /// that is no longer a valid choice is brought to the nearest valid one.
    pub fn perf_interval_ms(&self) -> Result<u32, CoreError> {
        let stored = self
            .db()
            .setting(KEY_INTERVAL)?
            .and_then(|v| v.parse::<u32>().ok());
        Ok(stored.map_or(cfg::SAMPLE_INTERVAL_DEFAULT_MS, perf_clamp_interval_ms))
    }

    /// The detail level of the overlay the user chose, 1 to 4; the default until one is chosen.
    pub fn perf_level(&self) -> Result<u32, CoreError> {
        let stored = self
            .db()
            .setting(KEY_LEVEL)?
            .and_then(|v| v.parse::<u32>().ok());
        Ok(stored.map_or(cfg::LEVEL_DEFAULT, perf_clamp_level))
    }

    /// Saves the detail level; `level` is brought into range and the saved value returned.
    pub fn set_perf_level(&self, level: u32) -> Result<u32, CoreError> {
        let valid = perf_clamp_level(level);
        self.db().set_setting(KEY_LEVEL, &valid.to_string())?;
        Ok(valid)
    }

    /// Saves the sampling interval; `ms` is brought to the nearest valid choice, which is returned.
    pub fn set_perf_interval_ms(&self, ms: u32) -> Result<u32, CoreError> {
        let valid = perf_clamp_interval_ms(ms);
        self.db().set_setting(KEY_INTERVAL, &valid.to_string())?;
        Ok(valid)
    }
}

/// Adds one recorded reading to the result of a block.
fn add_to_push(push: &mut PerfPush, recorded: &Recorded) {
    push.accepted += 1;
    for code in &recorded.issues {
        if !push.issues.iter().any(|c| c == code) {
            push.issues.push((*code).to_string());
        }
    }
    push.last = Some(live_of(recorded));
}

/// Whether a recording is due for a checkpoint.
fn checkpoint_due(live: &Live) -> bool {
    let now = live.recorder.series().duration_ms();
    now.saturating_sub(live.last_checkpoint_ms) >= cfg::CHECKPOINT_SECS * 1000
}
