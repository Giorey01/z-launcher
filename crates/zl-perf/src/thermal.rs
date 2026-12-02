//! Temperatures from `/sys/class/thermal/thermal_zone*` (`docs/spec/perf.md` §2).
//!
//! Each zone has a `type` (its name) and a `temp` in thousandths of a degree. Zones are chosen by
//! name, case-insensitively, and the hottest zone of a group is the value of the group:
//! - CPU: the name contains `cpu` (`cpu-0-0-usr`, `cpuss-0`, `mtktscpu`, `cpu_thermal`);
//! - GPU: the name contains `gpu` (`gpuss-0`, `gpu-usr`, `mtktsgpu`);
//! - battery: the name contains `battery` or is `bms`;
//! - skin: the name contains `skin`, or is `xo-therm` or `quiet-therm`.
//!
//! A reading is ignored when it is outside the range a device can have (-20 to 150 degrees); a
//! small whole number (under 200 in size) is taken to be degrees already, as some kernels write.

use crate::error::PerfError;

/// Lowest temperature taken as real, thousandths of a degree.
const MIN_MILLI_C: i64 = -20_000;
/// Highest temperature taken as real, thousandths of a degree.
const MAX_MILLI_C: i64 = 150_000;
/// Readings smaller in size than this are degrees, not thousandths.
const DEGREES_BELOW: i64 = 200;

/// A zone as read: its name and the text of its `temp` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneText {
    /// Content of the `type` file.
    pub kind: String,
    /// Content of the `temp` file.
    pub temp: String,
}

/// The temperatures of the groups, tenths of a degree, absent where no zone gave one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Temps {
    /// Hottest CPU zone.
    pub cpu_dc: Option<i32>,
    /// Hottest GPU zone.
    pub gpu_dc: Option<i32>,
    /// Hottest battery zone.
    pub battery_dc: Option<i32>,
    /// Hottest skin zone.
    pub skin_dc: Option<i32>,
}

/// A temperature file in tenths of a degree; the error when it is not a believable one.
pub fn parse_temp_dc(text: &str) -> Result<i32, PerfError> {
    let raw: i64 = text.trim().parse().map_err(|_| PerfError::ValueInvalid)?;
    if raw == 0 {
        // A zero is what a sensor that is not ready reports; a real reading is never exactly 0.
        return Err(PerfError::ValueInvalid);
    }
    let milli = if raw.abs() < DEGREES_BELOW {
        raw * 1000
    } else {
        raw
    };
    if !(MIN_MILLI_C..=MAX_MILLI_C).contains(&milli) {
        return Err(PerfError::ValueInvalid);
    }
    i32::try_from(milli / 100).map_err(|_| PerfError::ValueInvalid)
}

/// The group a zone name belongs to, as an index into the four fields of [`Temps`].
fn group_of(name: &str) -> Option<usize> {
    let n = name.trim().to_ascii_lowercase();
    if n.contains("cpu") {
        Some(0)
    } else if n.contains("gpu") {
        Some(1)
    } else if n.contains("battery") || n == "bms" {
        Some(2)
    } else if n.contains("skin") || n == "xo-therm" || n == "quiet-therm" {
        Some(3)
    } else {
        None
    }
}

/// The temperature of each group: the hottest believable zone of it.
pub fn pick_temps(zones: &[ZoneText]) -> Temps {
    let mut best: [Option<i32>; 4] = [None; 4];
    for zone in zones {
        let (Some(group), Ok(dc)) = (group_of(&zone.kind), parse_temp_dc(&zone.temp)) else {
            continue;
        };
        best[group] = best[group].max(Some(dc));
    }
    Temps {
        cpu_dc: best[0],
        gpu_dc: best[1],
        battery_dc: best[2],
        skin_dc: best[3],
    }
}
