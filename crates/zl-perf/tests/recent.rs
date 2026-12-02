//! The ring of recent frame times and the hitch rule (`docs/spec/perf.md` §4.1 and §5.1).

use zl_config::perf as cfg;
use zl_perf::{
    graph_points, run_stats, FrameTracker, HitchDetector, LatencyReading, RawReading, Recorder,
};

/// One frame at 60 Hz, nanoseconds.
const PERIOD_NS: i64 = 16_666_667;

/// A reading of these present times (ns); the ring counts as full above 120 frames.
fn reading(presents_ns: Vec<i64>) -> LatencyReading {
    let used = presents_ns.len();
    LatencyReading {
        refresh_period_ns: PERIOD_NS,
        presents_ns,
        used_rows: used,
        pending_rows: 0,
    }
}

/// Present times of frames `from..to`, one every 60 Hz period.
fn steady(from: i64, to: i64) -> Vec<i64> {
    (from..to).map(|i| 1_000_000_000 + i * PERIOD_NS).collect()
}

#[test]
fn the_ring_keeps_only_the_newest_frames() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("game", &reading(steady(0, 1)));
    let mut next = 1;
    while next < 700 {
        tracker.ingest("game", &reading(steady(next - 1, next + 100)));
        next += 100;
    }
    let ring = tracker.recent();
    assert_eq!(ring.len(), cfg::RECENT_FRAMES);
    assert!(ring.times_us().iter().all(|&t| t == 16_667));
    assert_eq!(ring.times_us().len(), ring.hitch_flags().len());
    assert_eq!(ring.refresh_us(), Some(16_667));
}

#[test]
fn overlapping_readings_put_each_frame_in_the_ring_once() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("game", &reading(steady(0, 100)));
    assert!(
        tracker.recent().is_empty(),
        "the first reading is a baseline"
    );
    let first = tracker.ingest("game", &reading(steady(40, 160)));
    assert_eq!(first.times_us.len(), 60);
    let second = tracker.ingest("game", &reading(steady(100, 220)));
    assert_eq!(second.times_us.len(), 60);
    let again = tracker.ingest("game", &reading(steady(100, 220)));
    assert!(again.times_us.is_empty());
    assert_eq!(tracker.recent().len(), 120);
}

#[test]
fn a_new_layer_empties_the_ring_but_keeps_the_display_period() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("one", &reading(steady(0, 10)));
    tracker.ingest("one", &reading(steady(5, 30)));
    assert_eq!(tracker.recent().len(), 20);
    tracker.ingest("two", &reading(steady(50, 60)));
    assert!(tracker.recent().is_empty());
    assert_eq!(tracker.recent().refresh_us(), Some(16_667));
    tracker.ingest("two", &reading(steady(55, 70)));
    assert_eq!(tracker.recent().len(), 10);
}

#[test]
fn a_clock_that_goes_back_empties_the_ring() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("game", &reading(steady(100, 110)));
    tracker.ingest("game", &reading(steady(105, 130)));
    assert!(!tracker.recent().is_empty());
    tracker.ingest("game", &reading(steady(0, 20)));
    assert!(tracker.recent().is_empty());
}

#[test]
fn one_slow_frame_among_sixty_is_one_hitch() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("game", &reading(steady(0, 1)));
    let mut presents = steady(0, 60);
    presents.push(presents[59] + 50_000_000);
    let out = tracker.ingest("game", &reading(presents));
    assert_eq!(out.times_us.len(), 60);
    assert_eq!(out.hitches, 1);
    let flags = tracker.recent().hitch_flags();
    assert_eq!(flags.iter().filter(|&&h| h).count(), 1);
    assert_eq!(flags.last(), Some(&true));
    assert_eq!(tracker.recent().times_us().last(), Some(&50_000));
}

#[test]
fn the_live_one_percent_low_waits_for_enough_frames_and_follows_the_slowest() {
    let mut tracker = FrameTracker::new();
    tracker.ingest("game", &reading(steady(0, 1)));
    tracker.ingest(
        "game",
        &reading(steady(0, cfg::RECENT_LOW_MIN_FRAMES as i64 - 5)),
    );
    assert_eq!(tracker.recent().low1_us(), None);
    let mut presents = steady(0, 200);
    presents.push(presents[199] + 40_000_000);
    tracker.ingest("game", &reading(presents));
    // 200 frames of 16.667 ms and one of 40 ms: 1% of 201 is rank 3, so the slowest does not count alone.
    assert_eq!(tracker.recent().low1_us(), Some(16_667));
    assert_eq!(tracker.recent().times_us().iter().max(), Some(&40_000));
}

#[test]
fn a_steady_slow_rhythm_is_not_a_stutter() {
    let mut detector = HitchDetector::new();
    assert!((0..200).all(|_| !detector.check(40_000)));
    // Twice the median but under the floor: not seen at 120 fps.
    let mut fast = HitchDetector::new();
    assert!((0..50).all(|_| !fast.check(8_333)));
    assert!(!fast.check(20_000));
}

#[test]
fn nothing_is_judged_before_enough_frames_are_known() {
    let mut detector = HitchDetector::new();
    for _ in 0..cfg::HITCH_MIN_HISTORY - 1 {
        assert!(!detector.check(16_667));
    }
    assert!(!detector.check(100_000), "too little history to judge");
    let mut known = HitchDetector::new();
    for _ in 0..cfg::HITCH_MIN_HISTORY {
        known.check(16_667);
    }
    assert!(known.check(100_000));
    // Exactly twice the median is not more than twice.
    let mut edge = HitchDetector::new();
    for _ in 0..cfg::HITCH_MIN_HISTORY {
        edge.check(20_000);
    }
    assert!(!edge.check(40_000));
    assert!(edge.check(40_001));
}

#[test]
fn a_run_of_hitches_does_not_hide_the_next_one() {
    let mut detector = HitchDetector::new();
    for _ in 0..40 {
        detector.check(16_667);
    }
    let hits = (0..5).filter(|_| detector.check(60_000)).count();
    assert_eq!(hits, 5, "the median of thirty frames moves slowly");
}

/// `--latency` text with these present times.
fn latency_text(presents_ns: &[i64]) -> String {
    let mut text = format!("{PERIOD_NS}\n");
    for p in presents_ns {
        text.push_str(&format!("{p} {p} {p}\n"));
    }
    text
}

/// A raw reading with only frames.
fn frames_reading(t_ms: u32, presents_ns: &[i64]) -> RawReading {
    RawReading {
        t_ms,
        layer: Some("game".into()),
        latency: Some(latency_text(presents_ns)),
        ..RawReading::default()
    }
}

#[test]
fn the_recorder_counts_hitches_per_sample_and_per_run() -> Result<(), Box<dyn std::error::Error>> {
    let mut recorder = Recorder::new();
    recorder.push(&frames_reading(0, &steady(0, 1)))?;
    let mut presents = steady(0, 60);
    presents.push(presents[59] + 50_000_000);
    let second = recorder.push(&frames_reading(1000, &presents))?;
    let window = second.sample.frames.ok_or("no frames")?;
    assert_eq!((window.frames, window.hitches), (60, 1));
    assert_eq!(second.hitches_total, 1);
    let last = *presents.last().ok_or("no frames")?;
    let more: Vec<i64> = (1..=60).map(|i| last + i * PERIOD_NS).collect();
    let third = recorder.push(&frames_reading(2000, &more))?;
    assert_eq!(third.sample.frames.ok_or("no frames")?.hitches, 0);
    assert_eq!(third.hitches_total, 1);
    assert_eq!(recorder.recent_frames().len(), 120);
    let stats = run_stats(recorder.series());
    assert_eq!(stats.frames.hitches, Some(1));
    let points = graph_points(&recorder.series().samples, 10);
    assert_eq!(
        points.iter().map(|p| p.hitches).collect::<Vec<_>>(),
        [0, 1, 0]
    );
    Ok(())
}

#[test]
fn a_run_without_frames_has_no_hitch_figure() {
    let mut recorder = Recorder::new();
    assert!(recorder.push(&RawReading::default()).is_ok());
    assert_eq!(run_stats(recorder.series()).frames.hitches, None);
}
