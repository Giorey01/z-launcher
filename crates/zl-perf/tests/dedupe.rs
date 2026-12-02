//! Counting each frame once across overlapping readings: the real-looking sequence and the cases
//! that break a naive counter.

mod common;

use common::{fixture, Res};
use zl_perf::{parse_latency, FrameEvent, FrameTracker, LatencyReading, RING_ROWS};

/// A reading of these present times (ns), with the ring as full as `used_rows` says.
fn reading(presents_ns: Vec<i64>, used_rows: usize) -> LatencyReading {
    LatencyReading {
        refresh_period_ns: 16_666_667,
        presents_ns,
        used_rows,
        pending_rows: 0,
    }
}

/// Present times of frames `from..to`, one every 16.667 ms from a base.
fn frames(from: i64, to: i64) -> Vec<i64> {
    (from..to).map(|i| 1_000_000_000 + i * 16_666_667).collect()
}

/// A reading of frames `from..to` of a ring that holds `ring` frames.
fn ring_reading(from: i64, to: i64, ring: usize) -> LatencyReading {
    let all = frames(from, to);
    let keep = all.len().saturating_sub(ring);
    let used = all.len().min(ring);
    reading(all[keep..].to_vec(), used)
}

#[test]
fn the_fixture_sequence_counts_every_frame_once() -> Res {
    let spec: serde_json::Value = serde_json::from_str(&fixture("latency_seq.json")?)?;
    let mut tracker = FrameTracker::new();
    let mut total = 0usize;
    for read in spec["reads"].as_array().ok_or("reads")? {
        let name = read["file"].as_str().ok_or("file")?;
        let out = tracker.ingest("game", &parse_latency(&fixture(name)?)?);
        let expected = read["frame_times"].as_u64().ok_or("frame_times")? as usize;
        assert_eq!(out.times_us.len(), expected, "{name}");
        let events: Vec<&str> = out.events.iter().map(|e| e.code()).collect();
        let wanted: Vec<&str> = read["events"]
            .as_array()
            .ok_or("events")?
            .iter()
            .filter_map(|e| e.as_str())
            .collect();
        assert_eq!(events, wanted, "{name}");
        total += out.times_us.len();
    }
    // 60 + 60 + 126 + 60: the 114 frames of the overrun that nobody saw are not invented.
    assert_eq!(total, 306);
    Ok(())
}

#[test]
fn the_frame_times_are_the_gaps_of_the_present_times_across_readings() -> Res {
    let spec: serde_json::Value = serde_json::from_str(&fixture("latency_seq.json")?)?;
    let mut tracker = FrameTracker::new();
    tracker.ingest("game", &parse_latency(&fixture("latency_seq_1.txt")?)?);
    // Frames 300..330, including the two hitches at 300 and 301, come in one reading whose
    // first frame is linked to the last frame of the previous reading.
    let out = tracker.ingest("game", &parse_latency(&fixture("latency_hitch.txt")?)?);
    let wanted: Vec<u32> = spec["hitch_frame_us"]
        .as_array()
        .ok_or("hitch")?
        .iter()
        .filter_map(|v| v.as_u64().map(|n| n as u32))
        .collect();
    assert_eq!(wanted.len(), 30);
    assert_eq!(out.times_us, wanted);
    assert!(out.times_us[0] > 30_000 && out.times_us[1] > 30_000);
    assert!(out.times_us[2] < 18_000);
    Ok(())
}

#[test]
fn the_same_reading_twice_adds_nothing() {
    let mut tracker = FrameTracker::new();
    let r = ring_reading(0, 100, 127);
    assert_eq!(tracker.ingest("g", &r).events, vec![FrameEvent::Baseline]);
    let again = tracker.ingest("g", &r);
    assert!(again.times_us.is_empty() && again.events.is_empty());
}

#[test]
fn a_paused_game_gives_no_frames_and_the_count_resumes() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("g", &ring_reading(0, 100, 127));
    for _ in 0..3 {
        assert!(tracker
            .ingest("g", &ring_reading(0, 100, 127))
            .times_us
            .is_empty());
    }
    let out = tracker.ingest("g", &ring_reading(0, 130, 127));
    assert_eq!(out.times_us.len(), 30);
}

#[test]
fn a_reading_with_no_frames_changes_nothing() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("g", &ring_reading(0, 100, 127));
    let out = tracker.ingest("g", &reading(Vec::new(), 1));
    assert!(out.times_us.is_empty() && out.events.is_empty());
    // The starting point survived: the next reading counts only what is new.
    assert_eq!(
        tracker
            .ingest("g", &ring_reading(0, 110, 127))
            .times_us
            .len(),
        10
    );
}

#[test]
fn a_changed_layer_starts_over_without_counting_the_old_frames() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("old", &ring_reading(0, 100, 127));
    let out = tracker.ingest("new", &ring_reading(0, 100, 127));
    assert_eq!(
        out.events,
        vec![FrameEvent::LayerChanged, FrameEvent::Baseline]
    );
    assert!(out.times_us.is_empty());
    assert_eq!(
        tracker
            .ingest("new", &ring_reading(0, 120, 127))
            .times_us
            .len(),
        20
    );
}

#[test]
fn a_clock_that_goes_back_resets_instead_of_counting() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("g", &ring_reading(1000, 1100, 127));
    let out = tracker.ingest("g", &ring_reading(0, 50, 127));
    assert_eq!(out.events, vec![FrameEvent::ClockBack]);
    assert!(out.times_us.is_empty());
    // From the new starting point the count goes on.
    assert_eq!(
        tracker
            .ingest("g", &ring_reading(0, 60, 127))
            .times_us
            .len(),
        10
    );
}

#[test]
fn an_overrun_ring_is_reported_and_the_first_frame_has_no_time() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("g", &ring_reading(0, 100, 127));
    // 300 frames later: only the last 127 are in the ring and none is the one counted before.
    let out = tracker.ingest("g", &ring_reading(0, 400, RING_ROWS));
    assert_eq!(out.events, vec![FrameEvent::FramesLost]);
    assert_eq!(out.times_us.len(), 126);
    // The reading after is linked normally.
    let next = tracker.ingest("g", &ring_reading(0, 460, RING_ROWS));
    assert!(next.events.is_empty());
    assert_eq!(next.times_us.len(), 60);
}

#[test]
fn a_gap_without_a_full_ring_is_not_a_loss() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("g", &ring_reading(0, 10, 127));
    // A 1 fps game: two frames a second apart, the ring holds all of it, none overlaps and
    // nothing is missing, so the first is linked to the last one counted.
    let last = frames(9, 10)[0];
    let sparse = reading(vec![last + 1_000_000_000, last + 2_000_000_000], 12);
    let out = tracker.ingest("g", &sparse);
    assert!(out.events.is_empty());
    assert_eq!(out.times_us, vec![1_000_000, 1_000_000]);
    assert_eq!(out.ignored, 0);
}

#[test]
fn a_slow_game_read_every_four_seconds_loses_nothing() {
    // 30 fps, 4 s between readings: 120 new frames, the ring of 127 still overlaps.
    let step = 33_333_333i64;
    let at = |i: i64| 5_000_000_000 + i * step;
    let read = |newest: i64| {
        let from = (newest - 126).max(0);
        reading(
            (from..=newest).map(at).collect(),
            (newest - from + 1) as usize,
        )
    };
    let mut tracker = FrameTracker::new();
    tracker.ingest("g", &read(126));
    let mut counted = 0;
    for k in 1..=5 {
        let out = tracker.ingest("g", &read(126 + 120 * k));
        assert!(out.events.is_empty(), "reading {k}");
        counted += out.times_us.len();
    }
    assert_eq!(counted, 600);
}

#[test]
fn a_pause_longer_than_a_frame_can_be_is_ignored_and_counted() {
    let mut tracker = FrameTracker::new();
    let base = 1_000_000_000i64;
    tracker.ingest("g", &reading(vec![base], 1));
    // 16.7 ms, then a 3 s stall, then 16.7 ms.
    let r = reading(
        vec![
            base + 16_700_000,
            base + 3_016_700_000,
            base + 3_033_400_000,
        ],
        3,
    );
    let out = tracker.ingest("g", &r);
    assert_eq!(out.times_us, vec![16_700, 16_700]);
    assert_eq!(out.ignored, 1);
}

#[test]
fn the_ring_full_threshold_is_the_boundary_of_a_loss() {
    for (used, lost) in [(119usize, false), (120, true)] {
        let mut tracker = FrameTracker::new();
        tracker.ingest("g", &reading(vec![1_000], 1));
        let presents: Vec<i64> = (0..used as i64).map(|i| 1_000_000 + i * 1000).collect();
        let out = tracker.ingest("g", &reading(presents, used));
        assert_eq!(out.events.contains(&FrameEvent::FramesLost), lost, "{used}");
        assert_eq!(out.times_us.len(), if lost { used - 1 } else { used });
    }
}
