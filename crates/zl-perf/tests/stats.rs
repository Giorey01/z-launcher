//! Percentiles, mean frame rate, per-metric summaries, graph points and the comparison.

mod common;

use common::Res;
use zl_perf::{
    compare, graph_points, percentile_rank, run_stats, FrameHistogram, FrameStat, FrameTimes,
    Metric, Sample, Series,
};

/// A series whose histogram holds `times` (microseconds) and nothing else.
fn series_of(times: &[u32]) -> Series {
    let mut series = Series::default();
    series.histogram.add_all(&FrameTimes(times.to_vec()));
    series
}

#[test]
fn the_rank_counts_from_the_slowest_and_is_at_least_one() {
    for (n, p1, p01) in [(0, 0, 0), (1, 1, 1), (99, 1, 1), (100, 1, 1), (101, 2, 1)] {
        assert_eq!(percentile_rank(n, 10), p1, "1% of {n}");
        assert_eq!(percentile_rank(n, 1), p01, "0.1% of {n}");
    }
    assert_eq!(percentile_rank(1000, 10), 10);
    assert_eq!(percentile_rank(1000, 1), 1);
    assert_eq!(percentile_rank(1001, 1), 2);
    assert_eq!(percentile_rank(30_000, 1), 30);
}

#[test]
fn the_low_is_the_time_at_the_rank_not_the_mean_of_the_worst() {
    // 1000 frames of 1000..=1999 us: the worst 10 are 1990..=1999.
    let times: Vec<u32> = (1000..2000).collect();
    let stats = run_stats(&series_of(&times));
    let f = &stats.frames;
    // 1% low: the 10th slowest, 1990 us. The mean of the worst 1% would be 1994.5 us.
    assert_eq!(f.fps_low1, Some(1_000_000.0 / 1990.0));
    assert_eq!(f.fps_low01, Some(1_000_000.0 / 1999.0));
    assert_eq!(f.frame_time_max_ms, Some(1.999));
    assert_eq!(f.frames, 1000);
}

#[test]
fn few_frames_make_the_slowest_the_low() {
    let stats = run_stats(&series_of(&[16_000, 16_500, 40_000]));
    assert_eq!(stats.frames.fps_low1, Some(25.0));
    assert_eq!(stats.frames.fps_low01, Some(25.0));
}

#[test]
fn the_mean_rate_is_one_over_the_mean_time_not_the_mean_of_rates() {
    // Nine frames of 10 ms (100 fps) and one of 100 ms (10 fps): mean time 19 ms.
    let mut times = vec![10_000; 9];
    times.push(100_000);
    let f = run_stats(&series_of(&times)).frames;
    let avg = f.fps_avg.unwrap_or_default();
    assert!((avg - 1000.0 / 19.0).abs() < 1e-9, "{avg}");
    assert!((f.frame_time_avg_ms.unwrap_or_default() - 19.0).abs() < 1e-9);
    // The mean of the rates would be 91 fps.
    assert!(avg < 55.0);
}

#[test]
fn a_run_without_frames_has_no_frame_statistics() {
    let mut series = Series::default();
    series.samples.push(Sample::at(1000));
    let f = run_stats(&series).frames;
    assert_eq!(f.frames, 0);
    assert!(f.fps_avg.is_none() && f.fps_low1.is_none() && f.fps_min.is_none());
    assert!(f.frame_time_max_ms.is_none());
}

#[test]
fn the_window_low_and_the_window_rate() -> Res {
    let w = FrameTimes(vec![16_000, 16_000, 40_000, 16_000])
        .window(10)
        .ok_or("no window")?;
    assert_eq!(
        (w.frames, w.sum_us, w.max_us, w.low1_us),
        (4, 88_000, 40_000, 40_000)
    );
    assert!((w.fps().unwrap_or_default() - 4.0 * 1e6 / 88_000.0).abs() < 1e-9);
    assert!(FrameTimes(Vec::new()).window(10).is_none());
    Ok(())
}

#[test]
fn the_histogram_walks_from_the_slowest_bin() {
    let mut h = FrameHistogram::default();
    h.add_many(10_000, 990);
    h.add_many(50_000, 9);
    h.add_many(90_000, 1);
    assert_eq!(h.total(), 1000);
    assert_eq!(h.percentile_us(10), Some(50_000));
    assert_eq!(h.percentile_us(1), Some(90_000));
    assert_eq!(h.percentile_us(500), Some(10_000));
    assert_eq!(h.min_us(), Some(10_000));
    assert_eq!(FrameHistogram::default().percentile_us(10), None);
}

#[test]
fn absent_values_are_not_zeros_in_the_summaries() {
    let mut series = Series::default();
    for (t, cpu) in [
        (0u32, Some(400)),
        (1000, None),
        (2000, Some(600)),
        (3000, None),
    ] {
        let mut s = Sample::at(t);
        s.temp_cpu_dc = cpu;
        series.samples.push(s);
    }
    let stats = run_stats(&series);
    let temp = stats.metric(Metric::TempCpu);
    let temp = temp.map(|m| (m.count, m.mean, m.min, m.max));
    assert_eq!(temp, Some((2, 50.0, 40.0, 60.0)));
    assert!(stats.metric(Metric::TempGpu).is_none());
    assert_eq!((stats.duration_ms, stats.samples), (3000, 4));
}

#[test]
fn power_comes_from_the_current_and_the_voltage_and_ignores_the_sign() {
    let mut s = Sample::at(0);
    s.battery_ma = Some(-1500);
    s.battery_mv = Some(4000);
    assert_eq!(s.power_mw(), Some(6000.0));
    assert_eq!(s.value(Metric::PowerMw), Some(6000.0));
    s.battery_mv = None;
    assert_eq!(s.power_mw(), None);
}

#[test]
fn core_frequencies_average_only_the_cores_that_are_online() {
    let mut s = Sample::at(0);
    s.cpu_freq_mhz = Some(vec![1800, 0, 2400, 0]);
    assert_eq!(s.value(Metric::CpuFreqMhz), Some(2100.0));
    s.cpu_freq_mhz = Some(vec![0, 0]);
    assert_eq!(s.value(Metric::CpuFreqMhz), None);
}

#[test]
fn the_window_rates_give_the_min_and_the_max() {
    let mut series = Series::default();
    for (t, times) in [
        (1000u32, vec![10_000; 10]),
        (2000, vec![20_000; 10]),
        (3000, vec![]),
    ] {
        let mut s = Sample::at(t);
        s.frames = FrameTimes(times).window(10);
        series.samples.push(s);
    }
    let f = run_stats(&series).frames;
    assert_eq!((f.fps_min, f.fps_max), (Some(50.0), Some(100.0)));
}

#[test]
fn a_long_series_is_reduced_to_the_points_of_a_graph() {
    let samples: Vec<Sample> = (0..10u32)
        .map(|i| {
            let mut s = Sample::at(i * 1000);
            s.temp_cpu_dc = (i % 2 == 0).then_some(400 + i as i32 * 10);
            s.frames = FrameTimes(vec![if i < 8 { 10_000 } else { 20_000 }; 4]).window(10);
            s
        })
        .collect();
    let all = graph_points(&samples, 100);
    assert_eq!(all.len(), 10);
    assert_eq!(all[0].values.len(), Metric::ALL.len());
    let points = graph_points(&samples, 3);
    // 10 samples in runs of 4: 4, 4 and 2.
    assert_eq!(points.len(), 3);
    assert_eq!(
        points.iter().map(|p| p.t_ms).collect::<Vec<_>>(),
        vec![0, 4000, 8000]
    );
    let fps = |p: usize| points[p].values[0];
    assert_eq!(fps(0), Some(100.0));
    assert_eq!(fps(2), Some(50.0));
    let temp = Metric::ALL.iter().position(|m| *m == Metric::TempCpu);
    // Samples 0 and 2 have it (40.0 and 42.0): the mean of the two, the odd ones are not zeros.
    assert_eq!(temp.and_then(|i| points[0].values[i]), Some(41.0));
    assert!(graph_points(&[], 10).is_empty());
    assert_eq!(graph_points(&samples, 0).len(), 1);
}

#[test]
fn comparing_two_runs_gives_the_difference_and_the_share() {
    let mut a = series_of(&[16_000; 100]);
    let mut b = series_of(&[20_000; 100]);
    let mut sa = Sample::at(1000);
    sa.temp_cpu_dc = Some(500);
    a.samples.push(sa);
    let mut sb = Sample::at(1000);
    sb.temp_cpu_dc = Some(600);
    sb.battery_ma = Some(-1000);
    sb.battery_mv = Some(4000);
    b.samples.push(sb);
    let c = compare(&run_stats(&a), &run_stats(&b));
    let fps = c
        .frames
        .iter()
        .find(|(s, _)| *s == FrameStat::FpsAvg)
        .map(|(_, d)| *d);
    let fps = fps.unwrap_or_default();
    assert_eq!((fps.a, fps.b), (Some(62.5), Some(50.0)));
    assert_eq!(fps.diff, Some(-12.5));
    assert_eq!(fps.diff_pct, Some(-20.0));
    let temp = c.metrics.iter().find(|m| m.metric == Metric::TempCpu);
    assert_eq!(
        temp.map(|m| (m.mean.diff, m.mean.diff_pct)),
        Some((Some(10.0), Some(20.0)))
    );
    // Power only exists in B: both values are kept, there is no difference to give.
    let power = c
        .metrics
        .iter()
        .find(|m| m.metric == Metric::PowerMw)
        .map(|m| m.mean);
    assert_eq!(
        power.map(|d| (d.a, d.b, d.diff, d.diff_pct)),
        Some((None, Some(4000.0), None, None))
    );
    // A metric neither run has is not listed.
    assert!(c.metrics.iter().all(|m| m.metric != Metric::GpuLoadPct));
}

#[test]
fn a_difference_from_zero_has_no_percentage() {
    let mut a = Series::default();
    let mut b = Series::default();
    let mut sa = Sample::at(0);
    sa.gpu_freq_mhz = Some(0);
    a.samples.push(sa);
    let mut sb = Sample::at(0);
    sb.gpu_freq_mhz = Some(300);
    b.samples.push(sb);
    let c = compare(&run_stats(&a), &run_stats(&b));
    let d = c
        .metrics
        .iter()
        .find(|m| m.metric == Metric::GpuFreqMhz)
        .map(|m| m.mean);
    assert_eq!(d.map(|d| (d.diff, d.diff_pct)), Some((Some(300.0), None)));
}
