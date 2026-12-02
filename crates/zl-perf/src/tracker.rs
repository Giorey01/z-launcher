//! Counting each frame once across readings that overlap (`docs/spec/perf.md` §4).
//!
//! `--latency` returns the last 127 frames, so two readings close in time share most of them. The
//! tracker keeps the present time of the last frame already counted and the layer the readings
//! came from, and counts only what is newer. It never invents a frame: when the ring was overrun
//! between two readings the loss is reported, not filled.

use zl_config::perf as cfg;

use crate::hitch::HitchDetector;
use crate::latency::LatencyReading;
use crate::recent::RecentFrames;

/// Something worth telling about a reading, beside its frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameEvent {
    /// First reading, or the first after a reset: it only sets the starting point.
    Baseline,
    /// The readings now come from another layer; the starting point was reset.
    LayerChanged,
    /// The newest frame is older than the last one counted; the starting point was reset.
    ClockBack,
    /// More than a ring of frames went by between two readings; some were never seen.
    FramesLost,
}

impl FrameEvent {
    /// Stable code of the event.
    pub fn code(self) -> &'static str {
        match self {
            FrameEvent::Baseline => "baseline",
            FrameEvent::LayerChanged => "layer_changed",
            FrameEvent::ClockBack => "clock_back",
            FrameEvent::FramesLost => "frames_lost",
        }
    }
}

/// What a reading adds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ingested {
    /// Times of the new frames, microseconds, in order.
    pub times_us: Vec<u32>,
    /// Frames whose gap was a pause and not a frame time; their time was left out.
    pub ignored: u32,
    /// How many of them were hitches (`docs/spec/perf.md` §5.1).
    pub hitches: u32,
    /// Events of this reading.
    pub events: Vec<FrameEvent>,
}

/// Turns a gap between two present times into whole microseconds, at least one.
fn micros(gap_ns: i64) -> i64 {
    ((gap_ns + 500) / 1000).max(1)
}

/// The state that makes readings count each frame once.
#[derive(Debug, Clone, Default)]
pub struct FrameTracker {
    /// The layer of the previous reading.
    layer: Option<String>,
    /// Present time of the last frame counted, nanoseconds.
    last_ns: Option<i64>,
    /// Judges each counted frame against the ones before it.
    hitch: HitchDetector,
    /// The newest frame times, for the live graph.
    recent: RecentFrames,
}

impl FrameTracker {
    /// A tracker that has seen nothing.
    pub fn new() -> FrameTracker {
        FrameTracker::default()
    }

    /// Forgets the starting point (a new run, or a layer that came back).
    pub fn reset(&mut self) {
        self.layer = None;
        self.restart();
    }

    /// Forgets the starting point and the frames kept for the live view, not the layer.
    fn restart(&mut self) {
        self.last_ns = None;
        self.hitch.clear();
        self.recent.clear();
    }

    /// The newest individual frame times and the refresh period of the display.
    pub fn recent(&self) -> &RecentFrames {
        &self.recent
    }

    /// Counts the frames of `reading`, taken from `layer`, that were not counted before.
    pub fn ingest(&mut self, layer: &str, reading: &LatencyReading) -> Ingested {
        let mut out = Ingested::default();
        if self.layer.as_deref() != Some(layer) {
            if self.layer.is_some() {
                out.events.push(FrameEvent::LayerChanged);
            }
            self.layer = Some(layer.to_string());
            self.restart();
        }
        self.recent.set_refresh_ns(reading.refresh_period_ns);
        let Some(&newest) = reading.presents_ns.last() else {
            return out;
        };
        match self.last_ns {
            None => {
                out.events.push(FrameEvent::Baseline);
                self.last_ns = Some(newest);
            }
            Some(last) if newest < last => {
                out.events.push(FrameEvent::ClockBack);
                self.restart();
                self.last_ns = Some(newest);
            }
            Some(last) => self.count_new(reading, last, &mut out),
        }
        out
    }

    /// Adds a frame time, or counts it as ignored when it is longer than a frame can be. A kept
    /// frame is judged for a hitch and enters the ring of the live view.
    fn accept(&mut self, time_us: i64, out: &mut Ingested) {
        let ceiling = i64::from(cfg::MAX_FRAME_TIME_MS) * 1000;
        if time_us > ceiling {
            out.ignored += 1;
            return;
        }
        let time = u32::try_from(time_us).unwrap_or(u32::MAX);
        let hitch = self.hitch.check(time);
        out.hitches += u32::from(hitch);
        out.times_us.push(time);
        self.recent.push(time, hitch);
    }

    /// Counts the frames newer than `last`, linking the first to it unless frames were lost.
    fn count_new(&mut self, reading: &LatencyReading, last: i64, out: &mut Ingested) {
        let presents = &reading.presents_ns;
        let first_new = presents.partition_point(|&p| p <= last);
        let overlap = first_new > 0;
        let lost = !overlap && reading.ring_full() && first_new < presents.len();
        if lost {
            out.events.push(FrameEvent::FramesLost);
        }
        let mut previous = if lost { None } else { Some(last) };
        for &present in &presents[first_new..] {
            if let Some(before) = previous {
                self.accept(micros(present - before), out);
            }
            previous = Some(present);
        }
        if let Some(&newest) = presents.last() {
            self.last_ns = Some(newest);
        }
    }
}
