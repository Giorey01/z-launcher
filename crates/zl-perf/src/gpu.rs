//! Adreno GPU numbers from the files of `/sys/class/kgsl/kgsl-3d0` (`docs/spec/perf.md` §2).
//!
//! `gpu_busy_percentage` holds a percentage (`47 %`); `gpubusy` holds two counters, the cycles
//! the GPU was busy and the cycles that passed; the frequency files give hertz (`devfreq/cur_freq`)
//! or megahertz (`clock_mhz`).

use crate::error::PerfError;

/// A load from `gpu_busy_percentage` (one number, with or without `%`) or from `gpubusy` (two
/// counters: busy and total; a total of zero is an idle GPU). Per mille, at most 1000.
pub fn parse_gpu_load_pm(text: &str) -> Result<u32, PerfError> {
    let cleaned = text.replace('%', " ");
    let numbers: Vec<f64> = cleaned
        .split_whitespace()
        .map(|n| n.parse::<f64>().map_err(|_| PerfError::ValueInvalid))
        .collect::<Result<_, _>>()?;
    let percent = match numbers.as_slice() {
        [percent] => *percent,
        [busy, total] if *total > 0.0 => busy / total * 100.0,
        [_, _] => 0.0,
        _ => return Err(PerfError::ValueInvalid),
    };
    if !percent.is_finite() || percent < 0.0 {
        return Err(PerfError::ValueInvalid);
    }
    Ok((percent * 10.0).round().min(1000.0) as u32)
}

/// A GPU frequency in megahertz from a file that holds hertz (a million or more) or megahertz.
pub fn parse_gpu_freq_mhz(text: &str) -> Result<u32, PerfError> {
    let value: u64 = text.trim().parse().map_err(|_| PerfError::ValueInvalid)?;
    let mhz = if value >= 1_000_000 {
        (value + 500_000) / 1_000_000
    } else {
        value
    };
    u32::try_from(mhz).map_err(|_| PerfError::ValueInvalid)
}
