//! The text of `dumpsys SurfaceFlinger --latency <layer>` (`docs/spec/perf.md` §3).
//!
//! The first line is the refresh period of the display in nanoseconds; then come rows of three
//! numbers (desired present time, actual present time, frame ready time) on the monotonic clock.
//! The compositor keeps the last 127 frames in a ring: a slot never written reads `0 0 0`, a frame
//! queued but not yet presented has `i64::MAX` in its columns. Both are left out here.

use zl_config::perf as cfg;

use crate::error::PerfError;

/// Value the compositor writes for a time that is not known yet. A format fact.
const PENDING: i64 = i64::MAX;

/// Rows of the compositor's ring; a reading with at least [`RING_FULL_MIN_ROWS`] used rows has
/// seen the ring full and may have lost frames since the previous reading. A format fact.
pub const RING_ROWS: usize = 127;

/// Used rows from which the ring counts as full. A few less than [`RING_ROWS`] because some
/// devices keep a slot or two of the ring back.
pub const RING_FULL_MIN_ROWS: usize = 120;

/// What one `--latency` reading says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyReading {
    /// Refresh period of the display, nanoseconds.
    pub refresh_period_ns: i64,
    /// Present times of the frames already presented, strictly increasing, nanoseconds.
    pub presents_ns: Vec<i64>,
    /// Rows holding something: presented, pending or half filled (not the unused `0 0 0`).
    pub used_rows: usize,
    /// Rows of frames not presented yet.
    pub pending_rows: usize,
}

impl LatencyReading {
    /// Whether the ring looks full, so frames can have been overwritten since the last reading.
    pub fn ring_full(&self) -> bool {
        self.used_rows >= RING_FULL_MIN_ROWS
    }
}

/// How a row of three numbers counts.
enum Row {
    /// A frame that was presented, at this time.
    Presented(i64),
    /// A frame queued, not presented.
    Pending,
    /// An unused slot or a row with a time that makes no sense.
    Empty,
}

/// Reads one row of three numbers.
fn parse_row(line: &str) -> Result<Row, PerfError> {
    let mut times = [0i64; 3];
    let mut parts = line.split_whitespace();
    for slot in &mut times {
        let text = parts.next().ok_or(PerfError::LatencyInvalid)?;
        *slot = text.parse().map_err(|_| PerfError::LatencyInvalid)?;
    }
    if parts.next().is_some() {
        return Err(PerfError::LatencyInvalid);
    }
    if times.contains(&PENDING) {
        return Ok(Row::Pending);
    }
    if times.iter().any(|&t| t <= 0) {
        return Ok(Row::Empty);
    }
    Ok(Row::Presented(times[1]))
}

/// Parses the output of `--latency`. An empty text, a first line that is not a positive period,
/// a row that is not three numbers or more rows than the ring holds is an error.
pub fn parse_latency(text: &str) -> Result<LatencyReading, PerfError> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().ok_or(PerfError::LatencyEmpty)?;
    let refresh_period_ns: i64 = first.parse().map_err(|_| PerfError::LatencyInvalid)?;
    if refresh_period_ns <= 0 {
        return Err(PerfError::LatencyInvalid);
    }
    let mut reading = LatencyReading {
        refresh_period_ns,
        presents_ns: Vec::new(),
        used_rows: 0,
        pending_rows: 0,
    };
    let mut rows = 0usize;
    for line in lines {
        rows += 1;
        if rows > cfg::MAX_FRAMES_PER_READING {
            return Err(PerfError::LatencyInvalid);
        }
        match parse_row(line)? {
            Row::Presented(t) => {
                reading.used_rows += 1;
                reading.presents_ns.push(t);
            }
            Row::Pending => {
                reading.used_rows += 1;
                reading.pending_rows += 1;
            }
            Row::Empty => {
                if !line.split_whitespace().all(|n| n == "0") {
                    reading.used_rows += 1;
                }
            }
        }
    }
    reading.presents_ns.sort_unstable();
    reading.presents_ns.dedup();
    Ok(reading)
}
