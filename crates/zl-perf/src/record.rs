//! The recorder: raw readings (text the app read) in, samples and the run's series out.
//!
//! One [`RawReading`] is one sampling instant. The recorder parses what it can, leaves out what it
//! cannot (with a code in `issues`), counts the new frames once, takes the CPU load from the
//! difference with the previous reading and appends a [`Sample`] to its [`Series`]. It does no I/O
//! and keeps nothing but the series and the little state those steps need.

use zl_config::perf as cfg;

use crate::cpu::{cpu_load, parse_freq_mhz, parse_proc_stat, CpuTimes};
use crate::error::PerfError;
use crate::frames::FrameTimes;
use crate::gpu::{parse_gpu_freq_mhz, parse_gpu_load_pm};
use crate::latency::parse_latency;
use crate::memory::parse_meminfo;
use crate::model::{Sample, Series};
use crate::recent::RecentFrames;
use crate::thermal::{pick_temps, ZoneText};
use crate::tracker::{FrameEvent, FrameTracker};

/// What the app read at one sampling instant. Every field is optional: what the device or the mode
/// does not give is left out, and the sample has no value for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawReading {
    /// Milliseconds since the recording started, on the app's clock.
    pub t_ms: u32,
    /// The layer `latency` was read from.
    pub layer: Option<String>,
    /// Output of `dumpsys SurfaceFlinger --latency <layer>`.
    pub latency: Option<String>,
    /// Content of `/proc/stat`.
    pub proc_stat: Option<String>,
    /// Content of `/proc/meminfo`.
    pub meminfo: Option<String>,
    /// Content of each core's `scaling_cur_freq`, by core; `None` for a core not readable.
    pub cpu_freqs_khz: Vec<Option<String>>,
    /// Content of `gpu_busy_percentage` or `gpubusy`.
    pub gpu_busy: Option<String>,
    /// Content of the GPU frequency file.
    pub gpu_freq: Option<String>,
    /// The thermal zones that could be read.
    pub thermal: Vec<ZoneText>,
    /// Battery current from Android, mA.
    pub battery_ma: Option<i32>,
    /// Battery voltage from Android, mV.
    pub battery_mv: Option<i32>,
    /// Battery temperature from Android, tenths of a degree.
    pub battery_temp_dc: Option<i32>,
    /// Android's thermal headroom times 1000.
    pub thermal_headroom_milli: Option<i32>,
}

/// What one reading produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The sample appended to the series.
    pub sample: Sample,
    /// Codes of what could not be read or was unusual (`docs/spec/perf.md` §11), without repeats.
    pub issues: Vec<&'static str>,
    /// Hitches of the whole recording so far, this sample included.
    pub hitches_total: u32,
}

/// Turns readings into a series.
#[derive(Debug, Default)]
pub struct Recorder {
    /// Counts frames once across readings.
    tracker: FrameTracker,
    /// The counters of the previous `/proc/stat` reading.
    previous_cpu: Option<CpuTimes>,
    /// What was recorded so far.
    series: Series,
}

/// Adds `code` to `issues` unless it is there.
fn note(issues: &mut Vec<&'static str>, code: &'static str) {
    if !issues.contains(&code) {
        issues.push(code);
    }
}

/// Notes the code of a failure.
fn fail(issues: &mut Vec<&'static str>, error: PerfError) {
    note(issues, error.code());
}

impl Recorder {
    /// A recorder with an empty series.
    pub fn new() -> Recorder {
        Recorder::default()
    }

    /// The series recorded so far.
    pub fn series(&self) -> &Series {
        &self.series
    }

    /// The newest individual frame times, for the live graph.
    pub fn recent_frames(&self) -> &RecentFrames {
        self.tracker.recent()
    }

    /// Drops the oldest samples beyond the last `keep`, for a view that only shows a window of the
    /// recent past. The frame histogram and the counters keep everything counted so far.
    pub fn keep_last_samples(&mut self, keep: usize) {
        let extra = self.series.samples.len().saturating_sub(keep);
        self.series.samples.drain(..extra);
    }

    /// Takes the series, leaving the recorder empty.
    pub fn into_series(self) -> Series {
        self.series
    }

    /// Adds one reading. `run_full` when the recording is at its longest or has the most samples.
    pub fn push(&mut self, reading: &RawReading) -> Result<Recorded, PerfError> {
        if self.series.samples.len() >= cfg::MAX_SAMPLES_PER_RUN
            || u64::from(reading.t_ms) > u64::from(cfg::MAX_RUN_SECS) * 1000
        {
            return Err(PerfError::RunFull);
        }
        let mut issues = Vec::new();
        let last = self.series.duration_ms();
        if reading.t_ms < last {
            note(&mut issues, "time_back");
        }
        let mut sample = Sample::at(reading.t_ms.max(last));
        self.read_frames(reading, &mut sample, &mut issues);
        self.read_cpu(reading, &mut sample, &mut issues);
        read_memory(reading, &mut sample, &mut issues);
        read_gpu(reading, &mut sample, &mut issues);
        read_temperatures(reading, &mut sample);
        sample.battery_ma = reading.battery_ma;
        sample.battery_mv = reading.battery_mv;
        sample.thermal_headroom_milli = reading.thermal_headroom_milli;
        self.series.samples.push(sample.clone());
        Ok(Recorded {
            sample,
            issues,
            hitches_total: self.series.hitches,
        })
    }

    /// The frames of the reading: parsed, counted once, put in the window and the histogram.
    fn read_frames(
        &mut self,
        reading: &RawReading,
        sample: &mut Sample,
        issues: &mut Vec<&'static str>,
    ) {
        let Some(text) = &reading.latency else { return };
        let parsed = match parse_latency(text) {
            Ok(parsed) => parsed,
            Err(error) => return fail(issues, error),
        };
        let layer = reading.layer.as_deref().unwrap_or_default();
        let counted = self.tracker.ingest(layer, &parsed);
        for event in counted.events {
            if event == FrameEvent::FramesLost {
                self.series.lost_gaps = self.series.lost_gaps.saturating_add(1);
            }
            if event != FrameEvent::Baseline {
                note(issues, event.code());
            }
        }
        if counted.ignored > 0 {
            self.series.ignored_frames = self.series.ignored_frames.saturating_add(counted.ignored);
            note(issues, "frames_ignored");
        }
        let hitches = counted.hitches;
        let times = FrameTimes(counted.times_us);
        sample.frames = times.window(cfg::LOW_1_PERMILLE).map(|mut w| {
            w.hitches = hitches;
            w
        });
        self.series.hitches = self.series.hitches.saturating_add(hitches);
        self.series.histogram.add_all(&times);
    }

    /// The CPU load (difference with the previous reading) and the core frequencies.
    fn read_cpu(
        &mut self,
        reading: &RawReading,
        sample: &mut Sample,
        issues: &mut Vec<&'static str>,
    ) {
        if let Some(text) = &reading.proc_stat {
            match parse_proc_stat(text) {
                Ok(now) => {
                    if let Some(load) = self.previous_cpu.as_ref().and_then(|p| cpu_load(p, &now)) {
                        sample.cpu_load_pm = i32::try_from(load.total_pm).ok();
                        sample.cpu_core_load_pm = Some(load.cores_pm);
                    }
                    self.previous_cpu = Some(now);
                }
                Err(error) => fail(issues, error),
            }
        }
        let freqs: Vec<u32> = reading
            .cpu_freqs_khz
            .iter()
            .map(|f| {
                f.as_deref()
                    .and_then(|t| parse_freq_mhz(t).ok())
                    .unwrap_or(0)
            })
            .collect();
        if freqs.iter().any(|&f| f > 0) {
            sample.cpu_freq_mhz = Some(freqs);
        } else if !reading.cpu_freqs_khz.is_empty() {
            note(issues, PerfError::ValueInvalid.code());
        }
    }
}

/// RAM in use and total.
fn read_memory(reading: &RawReading, sample: &mut Sample, issues: &mut Vec<&'static str>) {
    let Some(text) = &reading.meminfo else { return };
    match parse_meminfo(text) {
        Ok(memory) => {
            sample.ram_used_mb = i32::try_from(memory.used_mb()).ok();
            sample.ram_total_mb = i32::try_from(memory.total_mb()).ok();
        }
        Err(error) => fail(issues, error),
    }
}

/// GPU load and frequency.
fn read_gpu(reading: &RawReading, sample: &mut Sample, issues: &mut Vec<&'static str>) {
    if let Some(text) = &reading.gpu_busy {
        match parse_gpu_load_pm(text) {
            Ok(pm) => sample.gpu_load_pm = i32::try_from(pm).ok(),
            Err(error) => fail(issues, error),
        }
    }
    if let Some(text) = &reading.gpu_freq {
        match parse_gpu_freq_mhz(text) {
            Ok(mhz) => sample.gpu_freq_mhz = i32::try_from(mhz).ok(),
            Err(error) => fail(issues, error),
        }
    }
}

/// The temperatures of the zones; the battery's own reading from Android wins over its zone.
fn read_temperatures(reading: &RawReading, sample: &mut Sample) {
    let temps = pick_temps(&reading.thermal);
    sample.temp_cpu_dc = temps.cpu_dc;
    sample.temp_gpu_dc = temps.gpu_dc;
    sample.temp_skin_dc = temps.skin_dc;
    sample.temp_battery_dc = reading.battery_temp_dc.or(temps.battery_dc);
}
