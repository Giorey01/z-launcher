//! CPU load from `/proc/stat` and frequencies from `cpufreq` files (`docs/spec/perf.md` §2).
//!
//! `/proc/stat` counts time since boot, so a load is the difference between two readings: the
//! share of the time between them that was not idle. A load is in per mille (0..=1000).

use crate::error::PerfError;

/// Time a core spent, from the counters of its `/proc/stat` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreTimes {
    /// Ticks not idle: user, nice, system, irq, softirq, steal.
    pub busy: u64,
    /// All ticks: busy plus idle and iowait.
    pub total: u64,
}

/// The counters of all cores at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuTimes {
    /// The aggregate `cpu` line.
    pub all: CoreTimes,
    /// The `cpuN` lines as `(N, times)`, in the order of the file.
    pub cores: Vec<(u32, CoreTimes)>,
}

/// The load between two readings, per mille.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuLoad {
    /// All cores together.
    pub total_pm: u32,
    /// Each core present in both readings, in core order.
    pub cores_pm: Vec<u32>,
}

/// Counters of one line: the fields after the name. At least user, nice, system and idle.
fn times_of(fields: &[&str]) -> Result<CoreTimes, PerfError> {
    if fields.len() < 4 {
        return Err(PerfError::ProcStatInvalid);
    }
    let mut counters = Vec::with_capacity(8);
    for text in fields.iter().take(8) {
        counters.push(
            text.parse::<u64>()
                .map_err(|_| PerfError::ProcStatInvalid)?,
        );
    }
    let total: u64 = counters.iter().sum();
    let idle = counters[3] + counters.get(4).copied().unwrap_or(0);
    Ok(CoreTimes {
        busy: total.saturating_sub(idle),
        total,
    })
}

/// Parses the text of `/proc/stat`. A file with no aggregate `cpu` line, or one whose counters
/// are not numbers, is `proc_stat_invalid`.
pub fn parse_proc_stat(text: &str) -> Result<CpuTimes, PerfError> {
    let mut all = None;
    let mut cores = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let Some(rest) = name.strip_prefix("cpu") else {
            continue;
        };
        let fields: Vec<&str> = parts.collect();
        if rest.is_empty() {
            all = Some(times_of(&fields)?);
        } else if let Ok(index) = rest.parse::<u32>() {
            cores.push((index, times_of(&fields)?));
        }
    }
    Ok(CpuTimes {
        all: all.ok_or(PerfError::ProcStatInvalid)?,
        cores,
    })
}

/// Share of busy ticks in the interval from `before` to `after`, per mille. `None` when no time
/// passed or a counter went backwards (a reboot, a core that came back).
fn load_pm(before: CoreTimes, after: CoreTimes) -> Option<u32> {
    let total = after.total.checked_sub(before.total)?;
    let busy = after.busy.checked_sub(before.busy)?;
    if total == 0 {
        return None;
    }
    let pm = (busy.saturating_mul(1000) + total / 2) / total;
    Some(u32::try_from(pm.min(1000)).unwrap_or(1000))
}

/// The load between two readings of `/proc/stat`; `None` when the total cannot be told. A core
/// whose own counters cannot be compared is left out of the list.
pub fn cpu_load(before: &CpuTimes, after: &CpuTimes) -> Option<CpuLoad> {
    let total_pm = load_pm(before.all, after.all)?;
    let cores_pm = after
        .cores
        .iter()
        .filter_map(|(index, now)| {
            let was = before.cores.iter().find(|(i, _)| i == index)?;
            load_pm(was.1, *now)
        })
        .collect();
    Some(CpuLoad { total_pm, cores_pm })
}

/// Parses a `cpufreq` file (`scaling_cur_freq`: kilohertz) into megahertz, rounded.
pub fn parse_freq_mhz(text: &str) -> Result<u32, PerfError> {
    let khz: u64 = text.trim().parse().map_err(|_| PerfError::ValueInvalid)?;
    u32::try_from((khz + 500) / 1000).map_err(|_| PerfError::ValueInvalid)
}
