//! The recorder: raw readings from the fixtures in, samples and a run's statistics out.

mod common;

use common::{fixture, Res};
use zl_config::perf as cfg;
use zl_perf::{decode, encode, run_stats, Metric, PerfError, RawReading, Recorder, ZoneText};

/// A reading with the frames of a latency fixture and nothing else.
fn frames_only(t_ms: u32, latency: &str) -> Result<RawReading, Box<dyn std::error::Error>> {
    Ok(RawReading {
        t_ms,
        layer: Some("SurfaceView[game]@0(BLAST)#0".into()),
        latency: Some(fixture(latency)?),
        ..RawReading::default()
    })
}

/// A reading with every source the fixtures have.
fn full(t_ms: u32, latency: &str, stat: &str) -> Result<RawReading, Box<dyn std::error::Error>> {
    Ok(RawReading {
        proc_stat: Some(fixture(stat)?),
        meminfo: Some(fixture("meminfo.txt")?),
        cpu_freqs_khz: vec![
            Some(fixture("cpufreq_khz.txt")?),
            None,
            Some("2400000".into()),
        ],
        gpu_busy: Some(fixture("gpu_busy_percentage.txt")?),
        gpu_freq: Some(fixture("gpu_cur_freq.txt")?),
        thermal: vec![
            ZoneText {
                kind: "cpu-0-0-usr".into(),
                temp: "45300".into(),
            },
            ZoneText {
                kind: "gpuss-0".into(),
                temp: "47200".into(),
            },
            ZoneText {
                kind: "battery".into(),
                temp: "33400".into(),
            },
        ],
        battery_ma: Some(-2100),
        battery_mv: Some(3950),
        battery_temp_dc: Some(341),
        thermal_headroom_milli: Some(720),
        ..frames_only(t_ms, latency)?
    })
}

#[test]
fn a_full_reading_fills_every_value() -> Res {
    let mut rec = Recorder::new();
    let first = rec.push(&full(0, "latency_seq_1.txt", "proc_stat_a.txt")?)?;
    // The first reading has no earlier one: no frames and no load yet, and that is no error.
    assert!(first.sample.frames.is_none() && first.sample.cpu_load_pm.is_none());
    assert!(first.issues.is_empty(), "{:?}", first.issues);
    let second = rec.push(&full(1000, "latency_seq_2.txt", "proc_stat_b.txt")?)?;
    let s = &second.sample;
    assert_eq!(s.frames.map(|w| w.frames), Some(60));
    assert_eq!(s.cpu_load_pm, Some(166));
    assert_eq!(
        s.cpu_core_load_pm.as_deref(),
        Some(&[800, 250, 70, 70, 70, 70, 0, 0][..])
    );
    assert_eq!((s.ram_used_mb, s.ram_total_mb), (Some(6880), Some(11500)));
    assert_eq!(s.cpu_freq_mhz.as_deref(), Some(&[1805, 0, 2400][..]));
    assert_eq!((s.gpu_load_pm, s.gpu_freq_mhz), (Some(470), Some(680)));
    assert_eq!((s.temp_cpu_dc, s.temp_gpu_dc), (Some(453), Some(472)));
    // The battery's own reading wins over its thermal zone.
    assert_eq!(s.temp_battery_dc, Some(341));
    assert_eq!(s.power_mw(), Some(2100.0 * 3950.0 / 1000.0));
    assert_eq!(s.thermal_headroom_milli, Some(720));
    assert!(second.issues.is_empty(), "{:?}", second.issues);
    Ok(())
}

#[test]
fn a_run_adds_up_to_its_statistics_and_survives_storage() -> Res {
    let mut rec = Recorder::new();
    for (i, name) in [
        "latency_seq_1.txt",
        "latency_seq_2.txt",
        "latency_seq_3.txt",
    ]
    .into_iter()
    .enumerate()
    {
        rec.push(&frames_only(i as u32 * 1000, name)?)?;
    }
    let series = rec.into_series();
    let stats = run_stats(&series);
    assert_eq!(stats.frames.frames, 120);
    // The game runs at about 60 fps with two hitches.
    let fps = stats.frames.fps_avg.unwrap_or_default();
    assert!((55.0..62.0).contains(&fps), "{fps}");
    let low = stats.frames.fps_low1.unwrap_or_default();
    assert!(low < fps && low > 25.0, "{low}");
    assert_eq!(stats.duration_ms, 2000);
    assert!(stats.metrics.is_empty());
    assert_eq!(decode(&encode(&series)?)?, series);
    Ok(())
}

#[test]
fn the_overrun_is_counted_and_reported() -> Res {
    let mut rec = Recorder::new();
    rec.push(&frames_only(0, "latency_seq_3.txt")?)?;
    let lost = rec.push(&frames_only(4000, "latency_seq_4.txt")?)?;
    assert_eq!(lost.issues, vec!["frames_lost"]);
    assert_eq!(rec.series().lost_gaps, 1);
    assert_eq!(rec.series().histogram.total(), 126);
    Ok(())
}

#[test]
fn what_cannot_be_read_is_left_out_with_a_code() -> Res {
    let mut rec = Recorder::new();
    let bad = RawReading {
        t_ms: 0,
        latency: Some(fixture("latency_garbage_row.txt")?),
        proc_stat: Some(fixture("proc_stat_broken.txt")?),
        meminfo: Some(fixture("meminfo_broken.txt")?),
        gpu_busy: Some("busy".into()),
        gpu_freq: Some("fast".into()),
        cpu_freqs_khz: vec![None, Some("-".into())],
        ..RawReading::default()
    };
    let out = rec.push(&bad)?;
    assert_eq!(
        out.issues,
        vec![
            "latency_invalid",
            "proc_stat_invalid",
            "value_invalid",
            "meminfo_invalid"
        ]
    );
    let s = out.sample;
    assert!(s.frames.is_none() && s.cpu_load_pm.is_none() && s.ram_used_mb.is_none());
    assert!(s.gpu_load_pm.is_none() && s.gpu_freq_mhz.is_none() && s.cpu_freq_mhz.is_none());
    // Without Shizuku none of those texts exist at all, and the sample is simply empty.
    let plain = rec.push(&RawReading {
        t_ms: 1000,
        battery_ma: Some(-1200),
        battery_mv: Some(3800),
        ..RawReading::default()
    })?;
    assert!(plain.issues.is_empty());
    assert_eq!(plain.sample.value(Metric::PowerMw), Some(4560.0));
    assert_eq!(plain.sample.value(Metric::Fps), None);
    Ok(())
}

#[test]
fn a_clock_going_back_does_not_break_the_order() -> Res {
    let mut rec = Recorder::new();
    rec.push(&RawReading {
        t_ms: 5000,
        ..RawReading::default()
    })?;
    let late = rec.push(&RawReading {
        t_ms: 4000,
        ..RawReading::default()
    })?;
    assert_eq!(late.issues, vec!["time_back"]);
    assert_eq!(late.sample.t_ms, 5000);
    assert!(encode(rec.series()).is_ok());
    Ok(())
}

#[test]
fn a_recording_stops_at_its_longest_duration_and_most_samples() {
    let mut rec = Recorder::new();
    let past = cfg::MAX_RUN_SECS * 1000 + 1;
    let too_long = RawReading {
        t_ms: past,
        ..RawReading::default()
    };
    assert_eq!(rec.push(&too_long), Err(PerfError::RunFull));
    let edge = RawReading {
        t_ms: cfg::MAX_RUN_SECS * 1000,
        ..RawReading::default()
    };
    assert!(rec.push(&edge).is_ok());
    let mut rec = Recorder::new();
    for i in 0..cfg::MAX_SAMPLES_PER_RUN {
        let r = RawReading {
            t_ms: i as u32,
            ..RawReading::default()
        };
        assert!(rec.push(&r).is_ok());
    }
    assert_eq!(rec.push(&RawReading::default()), Err(PerfError::RunFull));
}
