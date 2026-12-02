//! The performance half of the [`Core`] object (RF-91..93, `docs/spec/perf.md`): recordings of the
//! frame rate, loads, temperatures and power of a game, pushed in blocks by the app and read back
//! as statistics, graphs and comparisons.
//!
//! The app reads the system (SurfaceFlinger, `/proc`, `/sys`, `BatteryManager`) and hands the
//! **text** to [`Core::perf_push`]; the core parses, counts each frame once and keeps the series.
//! A value the device did not give is absent (`None`), never zero. Failures of the series carry a
//! code in a `CoreError::Data` whose `code` starts with `perf_` (`perf_blob_corrupt`,
//! `perf_layer_not_found`...).

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// A quantity a graph or a statistic can show, in its natural unit: frames per second, the
    /// slowest frame in ms, mA, mV, mW, degrees Celsius, MB, MHz, percent, thermal headroom (1.0 is
    /// where Android starts to limit the device).
    PerfMetric <=> core::PerfMetric {
        Fps, FrameTimeMaxMs, BatteryMa, BatteryMv, PowerMw, TempBattery, RamUsedMb, CpuFreqMhz,
        CpuLoadPct, GpuLoadPct, GpuFreqMhz, TempCpu, TempGpu, TempSkin, ThermalHeadroom
    }
}
mirror_enum! {
    /// A statistic of the frames of a run.
    PerfFrameStat <=> core::PerfFrameStat {
        FpsAvg, FpsLow1, FpsLow01, FpsMin, FpsMax, FrameTimeAvgMs, FrameTimeMaxMs, Hitches
    }
}
mirror_record! {
    /// A thermal zone as the app read it.
    PerfZone <=> core::PerfZone {
        /// Content of the zone's `type` file.
        plain kind: String,
        /// Content of the zone's `temp` file.
        plain temp: String,
    }
}
mirror_record! {
    /// What the app read at one sampling instant; every field is optional.
    PerfReading <=> core::PerfReading {
        /// Milliseconds since the recording started, on the app's clock.
        plain t_ms: u32,
        /// The layer `latency` was read from.
        opt layer: String,
        /// Output of `dumpsys SurfaceFlinger --latency <layer>` (Shizuku).
        opt latency: String,
        /// Content of `/proc/stat` (Shizuku).
        opt proc_stat: String,
        /// Content of `/proc/meminfo`.
        opt meminfo: String,
        /// Content of each core's `scaling_cur_freq`, by core; `None` for one that is not readable.
        list cpu_freqs_khz: Option<String>,
        /// Content of the kgsl `gpu_busy_percentage` or `gpubusy` file (Shizuku).
        opt gpu_busy: String,
        /// Content of the GPU frequency file (Shizuku).
        opt gpu_freq: String,
        /// The thermal zones that could be read.
        list thermal: PerfZone,
        /// Battery current from Android, mA (negative while discharging).
        opt battery_ma: i32,
        /// Battery voltage from Android, mV.
        opt battery_mv: i32,
        /// Battery temperature from Android, tenths of a degree.
        opt battery_temp_dc: i32,
        /// Android's thermal headroom times 1000.
        opt thermal_headroom_milli: i32,
    }
}
mirror_record! {
    /// How a recording or a live view starts.
    PerfStart <=> core::PerfStart {
        /// The game, required to record.
        opt game_id: i64,
        /// Sampling interval the app uses, ms; brought to the nearest of the valid choices.
        plain interval_ms: u32,
        /// Whether Shizuku is giving the frame and GPU data.
        plain shizuku: bool,
        /// Start, Unix seconds.
        plain started_at: i64,
        /// `true` stores the series (a recording); `false` keeps only a window in memory.
        plain record: bool,
    }
}
mirror_record! {
    /// The value of one metric.
    PerfValue <=> core::PerfValue {
        /// Which metric.
        plain metric: PerfMetric,
        /// Its value in the natural unit.
        plain value: f64,
    }
}
mirror_record! {
    /// The values of one reading, for the live view.
    PerfLive <=> core::PerfLive {
        /// Milliseconds since the start.
        plain t_ms: u32,
        /// The metrics the reading has; the others are absent.
        list values: PerfValue,
        /// Codes of what could not be read or was unusual (`latency_invalid`, `frames_lost`...).
        list issues: String,
        /// Hitches among the frames of this reading; absent when it had no frames.
        opt hitches: u32,
        /// Hitches since the run started.
        plain hitches_total: u32,
    }
}
mirror_record! {
    /// The individual frame times of the live view, for the stutter graph (memory only).
    PerfRecentFrames <=> core::PerfRecentFrames {
        /// Refresh period of the display, microseconds; absent until a reading gave it.
        opt refresh_us: u32,
        /// Frame times, microseconds, oldest first.
        list times_us: u32,
        /// For each time, whether it was a hitch.
        list hitch_flags: bool,
        /// The 1% low frame time of these frames, microseconds; absent while there are too few.
        opt low1_us: u32,
    }
}
mirror_record! {
    /// What pushing a block of readings did.
    PerfPush <=> core::PerfPush {
        /// Readings added.
        plain accepted: u32,
        /// The last reading added.
        opt last: PerfLive,
        /// Codes met in the block, without repeats.
        list issues: String,
        /// The run is full (longest duration or most samples): close it.
        plain full: bool,
    }
}
mirror_record! {
    /// A recording as listed.
    PerfRunInfo <=> core::PerfRunInfo {
        /// Identifier of the recording.
        plain id: i64,
        /// The game.
        plain game_id: i64,
        /// The play session it belongs to, if one was found.
        opt session_id: i64,
        /// Start, Unix seconds.
        plain started_at: i64,
        /// End (or last checkpoint), Unix seconds.
        plain ended_at: i64,
        /// Sampling interval, ms.
        plain interval_ms: u32,
        /// Whether Shizuku gave the frame data.
        plain shizuku: bool,
        /// Closed normally; `false` for one that was interrupted.
        plain complete: bool,
        /// Samples recorded.
        plain samples: u32,
        /// Frames counted.
        plain frames: u64,
        /// Mean frame rate.
        opt fps_avg: f64,
        /// 1% low frame rate.
        opt fps_low1: f64,
        /// 0.1% low frame rate.
        opt fps_low01: f64,
        /// Slowest frame, ms.
        opt frame_time_max_ms: f64,
        /// Mean power drawn, mW.
        opt power_avg_mw: f64,
        /// Highest temperature seen, degrees Celsius.
        opt temp_max_c: f64,
        /// Mean CPU load, percent.
        opt cpu_load_avg_pct: f64,
        /// Mean GPU load, percent.
        opt gpu_load_avg_pct: f64,
        /// Frames that stuttered; absent for a recording without frame data.
        opt hitches: u32,
    }
}
mirror_record! {
    /// One point of a graph: the value of each metric of the series' `metrics`, by position.
    PerfGraphPoint <=> core::PerfGraphPoint {
        /// Time of the point, ms since the start.
        plain t_ms: u32,
        /// The values, aligned with the series' `metrics`; `None` where the point has none.
        list values: Option<f64>,
        /// Hitches among the frames of the point.
        plain hitches: u32,
    }
}
mirror_record! {
    /// A series reduced to the points of a graph.
    PerfSeries <=> core::PerfSeries {
        /// Sampling interval, ms.
        plain interval_ms: u32,
        /// Time of the last sample, ms.
        plain duration_ms: u32,
        /// The metric of each position of a point's `values`.
        list metrics: PerfMetric,
        /// The points in time order.
        list points: PerfGraphPoint,
    }
}
mirror_record! {
    /// The frame statistics of a run; each is absent when the run has no frames.
    PerfFrameStats <=> core::PerfFrameStats {
        /// Frames counted.
        plain frames: u64,
        /// 1000 / mean frame time (not the mean of the rates).
        opt fps_avg: f64,
        /// Frame rate of the 1% low: the percentile of the frame times, from the slowest.
        opt fps_low1: f64,
        /// Frame rate of the 0.1% low.
        opt fps_low01: f64,
        /// The lowest of the windows' mean frame rates.
        opt fps_min: f64,
        /// The highest of the windows' mean frame rates.
        opt fps_max: f64,
        /// Mean frame time, ms.
        opt frame_time_avg_ms: f64,
        /// Slowest frame time, ms.
        opt frame_time_max_ms: f64,
        /// Times frames were lost between two readings.
        plain lost_gaps: u32,
        /// Frames left out because they were pauses.
        plain ignored_frames: u32,
        /// Frames that were hitches; absent when the run has no frames.
        opt hitches: u32,
    }
}
mirror_record! {
    /// The summary of one metric over the samples that have it.
    PerfMetricStats <=> core::PerfMetricStats {
        /// The metric.
        plain metric: PerfMetric,
        /// Samples with a value.
        plain count: u32,
        /// Mean.
        plain mean: f64,
        /// Lowest.
        plain min: f64,
        /// Highest.
        plain max: f64,
    }
}
mirror_record! {
    /// The statistics of a recording.
    PerfStats <=> core::PerfStats {
        /// Time of the last sample, ms.
        plain duration_ms: u32,
        /// Samples.
        plain samples: u32,
        /// The frame statistics.
        plain frames: PerfFrameStats,
        /// The other metrics that have at least one value.
        list metrics: PerfMetricStats,
    }
}
mirror_record! {
    /// One statistic in two recordings.
    PerfDelta <=> core::PerfDelta {
        /// The value in the first.
        opt a: f64,
        /// The value in the second.
        opt b: f64,
        /// `b - a`, when both exist.
        opt diff: f64,
        /// The difference as a percentage of `a`, when both exist and `a` is not zero.
        opt diff_pct: f64,
    }
}
mirror_record! {
    /// A frame statistic compared.
    PerfFrameDelta <=> core::PerfFrameDelta {
        /// Which statistic.
        plain stat: PerfFrameStat,
        /// Its values and difference.
        plain delta: PerfDelta,
    }
}
mirror_record! {
    /// A metric compared: its mean, lowest and highest value.
    PerfMetricDelta <=> core::PerfMetricDelta {
        /// Which metric.
        plain metric: PerfMetric,
        /// Change of the mean.
        plain mean: PerfDelta,
        /// Change of the lowest value.
        plain min: PerfDelta,
        /// Change of the highest value.
        plain max: PerfDelta,
    }
}
mirror_record! {
    /// Two recordings side by side: `b - a`.
    PerfComparison <=> core::PerfComparison {
        /// The frame statistics.
        list frames: PerfFrameDelta,
        /// The other metrics either has.
        list metrics: PerfMetricDelta,
    }
}

mirror_record! {
    /// How the app paces its sampling (numbers of `zl-config`).
    PerfSamplerPlan <=> core::PerfSamplerPlan {
        /// Readings per block to the core while nobody watches the live view.
        plain block_readings: u32,
        /// Longest a block is held back, ms.
        plain block_max_ms: u32,
        /// Readings per block while the live view is watched.
        plain live_block_readings: u32,
        /// Most thermal zones read at each reading.
        plain max_thermal_zones: u32,
        /// Readings without frames before the layer list is asked again.
        plain layer_gone_after: u32,
        /// First wait, in readings, before asking the layer list again when no layer was found.
        plain layer_retry_min: u32,
        /// Longest wait between two asks, in readings.
        plain layer_retry_max: u32,
    }
}

/// The pacing of the app's sampling: block size, thermal zones to read, layer retries.
#[uniffi::export]
pub fn perf_sampler_plan() -> PerfSamplerPlan {
    core::perf_sampler_plan().into()
}

/// The sampling intervals the user can choose, ms, fastest first.
#[uniffi::export]
pub fn perf_interval_choices() -> Vec<u32> {
    core::perf_interval_choices()
}

/// The interval used until the user picks one, ms.
#[uniffi::export]
pub fn perf_default_interval_ms() -> u32 {
    core::perf_default_interval_ms()
}

/// The detail levels of the overlay, 1 (frame rate only) to 4 (everything).
#[uniffi::export]
pub fn perf_level_choices() -> Vec<u32> {
    core::perf_level_choices()
}

/// The level used until the user picks one.
#[uniffi::export]
pub fn perf_default_level() -> u32 {
    core::perf_default_level()
}

/// The valid sampling interval nearest to `ms`.
#[uniffi::export]
pub fn perf_clamp_interval_ms(ms: u32) -> u32 {
    core::perf_clamp_interval_ms(ms)
}

/// The layer to read the frames of `package` from, given the output of
/// `dumpsys SurfaceFlinger --list`. `CoreError::Data` with `perf_layer_not_found` when none is the
/// game's.
#[uniffi::export]
pub fn perf_pick_layer(list: String, package: String) -> Res<String> {
    Ok(core::perf_pick_layer(&list, &package)?)
}

#[uniffi::export]
impl Core {
    /// Starts a recording (stored) or a live view (memory only); returns the handle the other
    /// calls use. A recording needs `game_id`.
    pub fn perf_start(&self, start: PerfStart) -> Res<u64> {
        Ok(self.service().perf_start(&start.into())?)
    }

    /// Adds a block of readings, in order, to a run. At most 240 readings a block. Cheap: it only
    /// computes in memory; the series is saved every minute and at the close.
    pub fn perf_push(&self, handle: u64, readings: Vec<PerfReading>) -> Res<PerfPush> {
        let readings: Vec<core::PerfReading> = readings.into_iter().map(Into::into).collect();
        Ok(self.service().perf_push(handle, &readings)?.into())
    }

    /// The latest individual frame times of a run in progress, for the stutter graph. Cheap:
    /// memory only, at most 300 numbers.
    pub fn perf_recent_frames(&self, handle: u64) -> Res<PerfRecentFrames> {
        Ok(self.service().perf_recent_frames(handle)?.into())
    }

    /// The curve of the recent past of a run in progress, at most `max_points` points.
    pub fn perf_recent(&self, handle: u64, max_points: u32) -> Res<PerfSeries> {
        Ok(self.service().perf_recent(handle, max_points)?.into())
    }

    /// Ends a run at `ended_at` (Unix seconds). A recording is saved, pruned and linked to its
    /// play session and returned; a live view, or a recording with no sample, gives `None`.
    pub fn perf_stop(&self, handle: u64, ended_at: i64) -> Res<Option<PerfRunInfo>> {
        Ok(self.service().perf_stop(handle, ended_at)?.map(Into::into))
    }

    /// The recordings of a game, newest first (the last 20).
    pub fn perf_runs(&self, game_id: i64) -> Res<Vec<PerfRunInfo>> {
        let runs = self.service().perf_runs(game_id)?;
        Ok(runs.into_iter().map(Into::into).collect())
    }

    /// The statistics of a recording.
    pub fn perf_run_stats(&self, run_id: i64) -> Res<PerfStats> {
        Ok(self.service().perf_run_stats(run_id)?.into())
    }

    /// The curve of a recording as at most `max_points` points.
    pub fn perf_run_series(&self, run_id: i64, max_points: u32) -> Res<PerfSeries> {
        Ok(self.service().perf_run_series(run_id, max_points)?.into())
    }

    /// Two recordings side by side: `b - a` for each statistic.
    pub fn perf_compare(&self, a: i64, b: i64) -> Res<PerfComparison> {
        Ok(self.service().perf_compare(a, b)?.into())
    }

    /// Deletes a recording.
    pub fn perf_delete_run(&self, run_id: i64) -> Res<()> {
        Ok(self.service().perf_delete_run(run_id)?)
    }

    /// Whether a game is recorded every time it runs.
    pub fn perf_game_always(&self, game_id: i64) -> Res<bool> {
        Ok(self.service().perf_game_always(game_id)?)
    }

    /// Records a game every time it runs, or stops doing so.
    pub fn set_perf_game_always(&self, game_id: i64, always: bool) -> Res<()> {
        Ok(self.service().set_perf_game_always(game_id, always)?)
    }

    /// The games recorded every time they run.
    pub fn perf_always_games(&self) -> Res<Vec<i64>> {
        Ok(self.service().perf_always_games()?)
    }

    /// The sampling interval the user chose, ms (the default until one is chosen).
    pub fn perf_interval_ms(&self) -> Res<u32> {
        Ok(self.service().perf_interval_ms()?)
    }

    /// The detail level of the performance overlay, 1 to 4 (the default until one is chosen).
    pub fn perf_level(&self) -> Res<u32> {
        Ok(self.service().perf_level()?)
    }

    /// Saves the detail level, brought into 1..=4; the saved value is returned.
    pub fn set_perf_level(&self, level: u32) -> Res<u32> {
        Ok(self.service().set_perf_level(level)?)
    }

    /// Saves the sampling interval, brought to the nearest valid choice, which is returned.
    pub fn set_perf_interval_ms(&self, ms: u32) -> Res<u32> {
        Ok(self.service().set_perf_interval_ms(ms)?)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// A file of `fixtures/perf`.
    fn fixture(name: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/perf")
            .join(name);
        fs::read_to_string(path).unwrap_or_default()
    }

    /// A core over one game; the core and the game's id.
    fn core_with_game(dir: &std::path::Path) -> Result<(std::sync::Arc<Core>, i64), CoreError> {
        let roms = dir.join("Games/gba");
        fs::create_dir_all(&roms).map_err(|_| CoreError::Io)?;
        fs::write(roms.join("Alpha.gba"), b"a").map_err(|_| CoreError::Io)?;
        let core = Core::new(dir.join("data").to_string_lossy().into_owned())?;
        core.add_root(dir.join("Games").to_string_lossy().into_owned(), None)?;
        core.scan(std::sync::Arc::new(NoListener))?;
        let id = core
            .games(Some("gba".into()))?
            .first()
            .map(|g| g.id)
            .ok_or(CoreError::NotFound)?;
        Ok((core, id))
    }

    /// A scan listener that ignores everything.
    struct NoListener;

    impl crate::scan::ScanListener for NoListener {
        fn on_event(&self, _event: crate::scan::ScanEvent) {}
    }

    /// A reading with the frames of a fixture.
    fn reading(t_ms: u32, latency: &str) -> PerfReading {
        PerfReading {
            t_ms,
            layer: Some("SurfaceView[game]@0(BLAST)#0".into()),
            latency: Some(fixture(latency)),
            proc_stat: None,
            meminfo: Some(fixture("meminfo.txt")),
            cpu_freqs_khz: vec![Some(fixture("cpufreq_khz.txt")), None],
            gpu_busy: None,
            gpu_freq: None,
            thermal: vec![PerfZone {
                kind: "cpu-0-0-usr".into(),
                temp: "45300".into(),
            }],
            battery_ma: Some(-1500),
            battery_mv: Some(4000),
            battery_temp_dc: None,
            thermal_headroom_milli: None,
        }
    }

    /// Every metric survives the trip through the mirrored enum, in both directions.
    #[test]
    fn metrics_map_one_to_one() {
        for metric in core::PerfMetric::ALL {
            let ffi: PerfMetric = metric.into();
            let back: core::PerfMetric = ffi.into();
            assert_eq!(back, metric);
        }
        assert_eq!(core::PerfMetric::ALL.len(), 15);
    }

    /// A recording goes through the FFI types: start, push a block, stop, list, statistics, graph.
    #[test]
    fn a_recording_through_the_interface() -> Result<(), CoreError> {
        let dir = tempfile::tempdir().map_err(|_| CoreError::Io)?;
        let (core, game) = core_with_game(dir.path())?;
        let handle = core.perf_start(PerfStart {
            game_id: Some(game),
            interval_ms: 1000,
            shizuku: true,
            started_at: 5_000,
            record: true,
        })?;
        let block = vec![
            reading(0, "latency_seq_1.txt"),
            reading(1000, "latency_seq_2.txt"),
            reading(2000, "latency_seq_3.txt"),
        ];
        let push = core.perf_push(handle, block)?;
        assert_eq!((push.accepted, push.full), (3, false));
        let last = push.last.ok_or(CoreError::NotFound)?;
        let find = |m: PerfMetric| last.values.iter().find(|v| v.metric == m).map(|v| v.value);
        assert!(find(PerfMetric::Fps).is_some_and(|f| f > 55.0));
        assert_eq!(find(PerfMetric::TempCpu), Some(45.3));
        assert_eq!(find(PerfMetric::CpuFreqMhz), Some(1805.0));
        let info = core.perf_stop(handle, 5_003)?.ok_or(CoreError::NotFound)?;
        assert_eq!((info.frames, info.samples, info.complete), (120, 3, true));
        assert_eq!(core.perf_runs(game)?, vec![info.clone()]);
        let stats = core.perf_run_stats(info.id)?;
        assert_eq!(stats.frames.frames, 120);
        assert!(stats
            .metrics
            .iter()
            .any(|m| m.metric == PerfMetric::PowerMw));
        let series = core.perf_run_series(info.id, 10)?;
        assert_eq!(series.points.len(), 3);
        assert_eq!(series.metrics.len(), series.points[0].values.len());
        let cmp = core.perf_compare(info.id, info.id)?;
        assert!(cmp.frames.iter().all(|f| f.delta.diff == Some(0.0)));
        core.set_perf_game_always(game, true)?;
        assert_eq!(core.perf_always_games()?, vec![game]);
        core.perf_delete_run(info.id)?;
        assert!(core.perf_runs(game)?.is_empty());
        Ok(())
    }

    /// The live view hands the app the recent frame times and the level is remembered.
    #[test]
    fn the_live_view_and_the_level_through_the_interface() -> Result<(), CoreError> {
        let dir = tempfile::tempdir().map_err(|_| CoreError::Io)?;
        let (core, game) = core_with_game(dir.path())?;
        assert_eq!(core.perf_level()?, perf_default_level());
        assert_eq!(core.set_perf_level(3)?, 3);
        assert_eq!(core.perf_level()?, 3);
        assert_eq!(core.set_perf_level(99)?, 4);
        assert_eq!(perf_level_choices(), vec![1, 2, 3, 4]);
        let handle = core.perf_start(PerfStart {
            game_id: Some(game),
            interval_ms: 1000,
            shizuku: true,
            started_at: 1,
            record: false,
        })?;
        for (i, name) in ["latency_seq_1.txt", "latency_seq_2.txt"]
            .into_iter()
            .enumerate()
        {
            core.perf_push(handle, vec![reading(i as u32 * 1000, name)])?;
        }
        let recent = core.perf_recent_frames(handle)?;
        assert_eq!(recent.times_us.len(), 60);
        assert_eq!(recent.hitch_flags.len(), 60);
        assert_eq!(recent.refresh_us, Some(8_333));
        assert_eq!(
            core.perf_recent_frames(handle + 1).err(),
            Some(CoreError::NotFound)
        );
        Ok(())
    }

    /// The codes of the series reach the app as `Data` errors with a `perf_` prefix, and the
    /// other mistakes keep their own variants.
    #[test]
    fn failures_carry_codes() -> Result<(), CoreError> {
        let dir = tempfile::tempdir().map_err(|_| CoreError::Io)?;
        let (core, _) = core_with_game(dir.path())?;
        let missed = perf_pick_layer(fixture("layers_other_app.txt"), "org.x.y".into());
        assert_eq!(
            missed,
            Err(CoreError::Data {
                code: "perf_layer_not_found".into()
            })
        );
        assert_eq!(core.perf_run_stats(404).err(), Some(CoreError::NotFound));
        assert_eq!(core.perf_push(9, vec![]).err(), Some(CoreError::NotFound));
        let no_game = PerfStart {
            game_id: None,
            interval_ms: 1000,
            shizuku: false,
            started_at: 1,
            record: true,
        };
        assert_eq!(
            core.perf_start(no_game).err(),
            Some(CoreError::InvalidInput)
        );
        assert_eq!(perf_clamp_interval_ms(2100), 2000);
        assert_eq!(perf_interval_choices(), vec![500, 1000, 2000, 4000]);
        assert_eq!(perf_default_interval_ms(), 1000);
        Ok(())
    }
}
