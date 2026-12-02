//! What a recording holds: the samples, the frame histogram and the metrics a graph can show.
//!
//! Every value of a sample is optional: a value the system did not give is absent, never zero
//! (`docs/spec/perf.md` §2). Integers keep the unit the sources give (tenths of a degree, per
//! mille of a load); [`Metric`] and [`Sample::value`] turn them into the natural units.

use crate::frames::{FrameHistogram, FrameWindow};

/// A quantity a graph or a statistic can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Metric {
    /// Frames per second of the window (frames of the window over their summed time).
    Fps,
    /// The slowest frame of the window, milliseconds.
    FrameTimeMaxMs,
    /// Battery current, mA (negative while discharging).
    BatteryMa,
    /// Battery voltage, mV.
    BatteryMv,
    /// Power drawn, mW: the current's size times the voltage.
    PowerMw,
    /// Battery temperature, degrees Celsius.
    TempBattery,
    /// RAM in use, MB.
    RamUsedMb,
    /// Mean frequency of the online CPU cores, MHz.
    CpuFreqMhz,
    /// CPU load, percent.
    CpuLoadPct,
    /// GPU load, percent.
    GpuLoadPct,
    /// GPU frequency, MHz.
    GpuFreqMhz,
    /// CPU temperature, degrees Celsius.
    TempCpu,
    /// GPU temperature, degrees Celsius.
    TempGpu,
    /// Body (skin) temperature, degrees Celsius.
    TempSkin,
    /// Android's thermal headroom: 1.0 is the point where it starts to limit the device.
    ThermalHeadroom,
}

impl Metric {
    /// Every metric, in the order graph points list their values.
    pub const ALL: [Metric; 15] = [
        Metric::Fps,
        Metric::FrameTimeMaxMs,
        Metric::BatteryMa,
        Metric::BatteryMv,
        Metric::PowerMw,
        Metric::TempBattery,
        Metric::RamUsedMb,
        Metric::CpuFreqMhz,
        Metric::CpuLoadPct,
        Metric::GpuLoadPct,
        Metric::GpuFreqMhz,
        Metric::TempCpu,
        Metric::TempGpu,
        Metric::TempSkin,
        Metric::ThermalHeadroom,
    ];

    /// Whether the metric comes from the frames (its statistics are the frame statistics).
    pub fn is_frame(self) -> bool {
        matches!(self, Metric::Fps | Metric::FrameTimeMaxMs)
    }

    /// Stable name of the metric.
    pub fn as_str(self) -> &'static str {
        match self {
            Metric::Fps => "fps",
            Metric::FrameTimeMaxMs => "frame_time_max_ms",
            Metric::BatteryMa => "battery_ma",
            Metric::BatteryMv => "battery_mv",
            Metric::PowerMw => "power_mw",
            Metric::TempBattery => "temp_battery",
            Metric::RamUsedMb => "ram_used_mb",
            Metric::CpuFreqMhz => "cpu_freq_mhz",
            Metric::CpuLoadPct => "cpu_load_pct",
            Metric::GpuLoadPct => "gpu_load_pct",
            Metric::GpuFreqMhz => "gpu_freq_mhz",
            Metric::TempCpu => "temp_cpu",
            Metric::TempGpu => "temp_gpu",
            Metric::TempSkin => "temp_skin",
            Metric::ThermalHeadroom => "thermal_headroom",
        }
    }
}

/// One reading of everything, at `t_ms` after the start of the recording.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sample {
    /// Milliseconds since the recording started.
    pub t_ms: u32,
    /// The frames presented since the previous sample; absent without frames.
    pub frames: Option<FrameWindow>,
    /// Battery current, mA.
    pub battery_ma: Option<i32>,
    /// Battery voltage, mV.
    pub battery_mv: Option<i32>,
    /// Battery temperature, tenths of a degree.
    pub temp_battery_dc: Option<i32>,
    /// RAM in use, MB.
    pub ram_used_mb: Option<i32>,
    /// Total RAM, MB.
    pub ram_total_mb: Option<i32>,
    /// CPU load, per mille.
    pub cpu_load_pm: Option<i32>,
    /// GPU load, per mille.
    pub gpu_load_pm: Option<i32>,
    /// GPU frequency, MHz.
    pub gpu_freq_mhz: Option<i32>,
    /// CPU temperature, tenths of a degree.
    pub temp_cpu_dc: Option<i32>,
    /// GPU temperature, tenths of a degree.
    pub temp_gpu_dc: Option<i32>,
    /// Body temperature, tenths of a degree.
    pub temp_skin_dc: Option<i32>,
    /// Android's thermal headroom times 1000.
    pub thermal_headroom_milli: Option<i32>,
    /// Frequency of each core, MHz; 0 for a core that is offline or unreadable.
    pub cpu_freq_mhz: Option<Vec<u32>>,
    /// Load of each core, per mille.
    pub cpu_core_load_pm: Option<Vec<u32>>,
}

impl Sample {
    /// An empty sample at `t_ms`.
    pub fn at(t_ms: u32) -> Sample {
        Sample {
            t_ms,
            ..Sample::default()
        }
    }

    /// Power drawn, mW, from the current and the voltage when both are present.
    pub fn power_mw(&self) -> Option<f64> {
        let (ma, mv) = (self.battery_ma?, self.battery_mv?);
        Some(f64::from(ma.unsigned_abs()) * f64::from(mv) / 1000.0)
    }

    /// Mean frequency of the cores that are online, `None` when none is.
    fn mean_cpu_freq(&self) -> Option<f64> {
        let online: Vec<u32> = self
            .cpu_freq_mhz
            .as_ref()?
            .iter()
            .copied()
            .filter(|&f| f > 0)
            .collect();
        if online.is_empty() {
            return None;
        }
        Some(online.iter().map(|&f| f64::from(f)).sum::<f64>() / online.len() as f64)
    }

    /// The value of `metric` in its natural unit, `None` when the sample has none.
    pub fn value(&self, metric: Metric) -> Option<f64> {
        let tenth = |v: Option<i32>| v.map(|x| f64::from(x) / 10.0);
        let plain = |v: Option<i32>| v.map(f64::from);
        match metric {
            Metric::Fps => self.frames.and_then(|w| w.fps()),
            Metric::FrameTimeMaxMs => self.frames.map(|w| f64::from(w.max_us) / 1000.0),
            Metric::BatteryMa => plain(self.battery_ma),
            Metric::BatteryMv => plain(self.battery_mv),
            Metric::PowerMw => self.power_mw(),
            Metric::TempBattery => tenth(self.temp_battery_dc),
            Metric::RamUsedMb => plain(self.ram_used_mb),
            Metric::CpuFreqMhz => self.mean_cpu_freq(),
            Metric::CpuLoadPct => tenth(self.cpu_load_pm),
            Metric::GpuLoadPct => tenth(self.gpu_load_pm),
            Metric::GpuFreqMhz => plain(self.gpu_freq_mhz),
            Metric::TempCpu => tenth(self.temp_cpu_dc),
            Metric::TempGpu => tenth(self.temp_gpu_dc),
            Metric::TempSkin => tenth(self.temp_skin_dc),
            Metric::ThermalHeadroom => self.thermal_headroom_milli.map(|v| f64::from(v) / 1000.0),
        }
    }
}

/// A whole recording: the samples in time order and what the frames of all of them add up to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Series {
    /// The samples, in increasing `t_ms`.
    pub samples: Vec<Sample>,
    /// The times of every frame of the run.
    pub histogram: FrameHistogram,
    /// Times frames were lost between two readings (the ring was overrun).
    pub lost_gaps: u32,
    /// Frames whose time was left out because it was a pause, not a frame.
    pub ignored_frames: u32,
    /// Frames that were hitches. In a stored series this is the sum of the samples' hitches.
    pub hitches: u32,
}

impl Series {
    /// Time of the last sample, 0 for an empty series.
    pub fn duration_ms(&self) -> u32 {
        self.samples.last().map_or(0, |s| s.t_ms)
    }
}
