//! The parsers of the system's text: realistic fixtures and broken ones.

mod common;

use common::{fixture, Res};
use zl_perf::{
    clamp_interval_ms, cpu_load, parse_freq_mhz, parse_gpu_freq_mhz, parse_gpu_load_pm,
    parse_latency, parse_meminfo, parse_proc_stat, parse_temp_dc, pick_layer, pick_temps,
    PerfError, ZoneText,
};

#[test]
fn latency_reads_the_period_and_the_presented_frames() -> Res {
    let r = parse_latency(&fixture("latency_seq_1.txt")?)?;
    assert_eq!(r.refresh_period_ns, 8_333_333);
    assert_eq!(r.presents_ns.len(), 127);
    assert!(r.presents_ns.windows(2).all(|w| w[0] < w[1]));
    assert_eq!((r.used_rows, r.pending_rows), (127, 0));
    assert!(r.ring_full());
    Ok(())
}

#[test]
fn a_pending_frame_is_not_a_presented_one() -> Res {
    let r = parse_latency(&fixture("latency_seq_2.txt")?)?;
    assert_eq!(r.presents_ns.len(), 127);
    assert_eq!(r.pending_rows, 1);
    assert_eq!(r.used_rows, 128);
    Ok(())
}

#[test]
fn unused_slots_do_not_count_and_the_ring_is_not_full() -> Res {
    let r = parse_latency(&fixture("latency_partial.txt")?)?;
    assert_eq!(r.presents_ns.len(), 20);
    assert_eq!(r.used_rows, 20);
    assert!(!r.ring_full());
    let idle = parse_latency(&fixture("latency_idle.txt")?)?;
    assert!(idle.presents_ns.is_empty());
    assert_eq!((idle.used_rows, idle.pending_rows), (1, 1));
    Ok(())
}

#[test]
fn rows_with_zero_max_or_negative_times_are_left_out() -> Res {
    let text = "16666666\n\
        100\t200\t150\n\
        0\t300\t250\n\
        100\t9223372036854775807\t9223372036854775807\n\
        -5\t400\t350\n\
        500\t600\t550\n\
        500\t600\t550\n";
    let r = parse_latency(text)?;
    assert_eq!(r.presents_ns, vec![200, 600]);
    assert_eq!(r.pending_rows, 1);
    Ok(())
}

#[test]
fn broken_latency_texts_are_refused_with_a_code() -> Res {
    let code = |name: &str| -> Result<PerfError, Box<dyn std::error::Error>> {
        parse_latency(&fixture(name)?)
            .err()
            .ok_or_else(|| "parsed".into())
    };
    assert_eq!(code("latency_empty.txt")?, PerfError::LatencyEmpty);
    assert_eq!(code("latency_no_period.txt")?, PerfError::LatencyInvalid);
    assert_eq!(code("latency_garbage_row.txt")?, PerfError::LatencyInvalid);
    assert_eq!(code("latency_two_columns.txt")?, PerfError::LatencyInvalid);
    assert_eq!(parse_latency("0\n1 2 3\n"), Err(PerfError::LatencyInvalid));
    assert_eq!(parse_latency("  \n \n"), Err(PerfError::LatencyEmpty));
    Ok(())
}

#[test]
fn too_many_rows_are_refused() {
    let mut text = String::from("16666666\n");
    for i in 1..=600 {
        text.push_str(&format!("{i}\t{}\t{i}\n", i + 1));
    }
    assert_eq!(parse_latency(&text), Err(PerfError::LatencyInvalid));
}

#[test]
fn the_game_surface_beats_the_window_and_decoration_is_never_picked() -> Res {
    let list = fixture("layers_list.txt")?;
    assert_eq!(
        pick_layer(&list, "com.aethersx2.android")?,
        "SurfaceView[com.aethersx2.android/com.aethersx2.android.EmulationActivity]@0(BLAST)#0"
    );
    // The launcher's own layers are not the game's.
    assert_eq!(
        pick_layer(&list, "dev.zlauncher")?,
        "SurfaceView[dev.zlauncher/dev.zlauncher.MainActivity]@0(BLAST)#0"
    );
    Ok(())
}

#[test]
fn layer_fallbacks_and_misses() -> Res {
    assert_eq!(
        pick_layer(
            &fixture("layers_surface_no_blast.txt")?,
            "org.ppsspp.ppsspp"
        )?,
        "SurfaceView[org.ppsspp.ppsspp/org.ppsspp.ppsspp.PpssppActivity]@0#0"
    );
    assert_eq!(
        pick_layer(&fixture("layers_window_only.txt")?, "org.ppsspp.ppsspp")?,
        "org.ppsspp.ppsspp/org.ppsspp.ppsspp.PpssppActivity#0"
    );
    let other = fixture("layers_other_app.txt")?;
    assert_eq!(
        pick_layer(&other, "org.ppsspp.ppsspp"),
        Err(PerfError::LayerNotFound)
    );
    // A package that is only the start of another package's name is not a match.
    assert_eq!(
        pick_layer(&other, "com.other"),
        Err(PerfError::LayerNotFound)
    );
    assert_eq!(pick_layer(&other, ""), Err(PerfError::LayerNotFound));
    Ok(())
}

#[test]
fn cpu_load_is_the_busy_share_between_two_readings() -> Res {
    let a = parse_proc_stat(&fixture("proc_stat_a.txt")?)?;
    let b = parse_proc_stat(&fixture("proc_stat_b.txt")?)?;
    assert_eq!(a.cores.len(), 8);
    let load = cpu_load(&a, &b).ok_or("no load")?;
    assert_eq!(load.cores_pm, vec![800, 250, 70, 70, 70, 70, 0, 0]);
    // 133 busy ticks of 800: 16.6%.
    assert_eq!(load.total_pm, 166);
    // The same reading twice has no time between: no load, not zero.
    assert_eq!(cpu_load(&a, &a), None);
    // Counters that went backwards (a reboot) give nothing either.
    assert_eq!(cpu_load(&b, &a), None);
    Ok(())
}

#[test]
fn broken_proc_stat_is_refused() -> Res {
    for name in ["proc_stat_broken.txt", "proc_stat_short.txt"] {
        assert_eq!(
            parse_proc_stat(&fixture(name)?).err(),
            Some(PerfError::ProcStatInvalid),
            "{name}"
        );
    }
    assert_eq!(
        parse_proc_stat("cpu  1 2 x 4\n").err(),
        Some(PerfError::ProcStatInvalid)
    );
    Ok(())
}

#[test]
fn meminfo_gives_used_and_total() -> Res {
    let m = parse_meminfo(&fixture("meminfo.txt")?)?;
    assert_eq!((m.total_mb(), m.used_mb()), (11500, 6880));
    // Without MemAvailable: free + buffers + cached.
    let old = parse_meminfo(&fixture("meminfo_old.txt")?)?;
    assert_eq!((old.total_mb(), old.used_mb()), (2000, 1414));
    assert_eq!(
        parse_meminfo(&fixture("meminfo_broken.txt")?).err(),
        Some(PerfError::MeminfoInvalid)
    );
    Ok(())
}

#[test]
fn gpu_and_cpu_frequencies_and_load_in_their_formats() -> Res {
    assert_eq!(
        parse_gpu_load_pm(&fixture("gpu_busy_percentage.txt")?)?,
        470
    );
    assert_eq!(parse_gpu_load_pm(&fixture("gpubusy.txt")?)?, 526);
    assert_eq!(parse_gpu_load_pm("0 0\n")?, 0);
    assert_eq!(parse_gpu_load_pm("250 %")?, 1000);
    assert_eq!(parse_gpu_load_pm("abc"), Err(PerfError::ValueInvalid));
    assert_eq!(parse_gpu_load_pm("1 2 3"), Err(PerfError::ValueInvalid));
    assert_eq!(parse_gpu_freq_mhz(&fixture("gpu_cur_freq.txt")?)?, 680);
    assert_eq!(parse_gpu_freq_mhz(&fixture("gpu_clock_mhz.txt")?)?, 680);
    assert_eq!(parse_freq_mhz(&fixture("cpufreq_khz.txt")?)?, 1805);
    assert_eq!(parse_freq_mhz("-3"), Err(PerfError::ValueInvalid));
    Ok(())
}

#[test]
fn zones_are_picked_by_name_and_the_hottest_wins() -> Res {
    let json: serde_json::Value = serde_json::from_str(&fixture("thermal_zones.json")?)?;
    let zones: Vec<ZoneText> = json
        .as_array()
        .ok_or("not a list")?
        .iter()
        .map(|z| ZoneText {
            kind: z["type"].as_str().unwrap_or_default().to_string(),
            temp: z["temp"].as_str().unwrap_or_default().to_string(),
        })
        .collect();
    let t = pick_temps(&zones);
    // The -274 C cpu zone and the 0 gpu zone are not readings.
    assert_eq!(t.cpu_dc, Some(518));
    assert_eq!(t.gpu_dc, Some(499));
    assert_eq!(t.battery_dc, Some(334));
    assert_eq!(t.skin_dc, Some(387));
    assert_eq!(pick_temps(&[]), Default::default());
    Ok(())
}

#[test]
fn temperatures_in_degrees_or_thousandths_and_the_implausible() {
    assert_eq!(parse_temp_dc("45300\n"), Ok(453));
    assert_eq!(parse_temp_dc("45"), Ok(450));
    assert_eq!(parse_temp_dc("-5000"), Ok(-50));
    assert_eq!(parse_temp_dc("0"), Err(PerfError::ValueInvalid));
    assert_eq!(parse_temp_dc("-274000"), Err(PerfError::ValueInvalid));
    assert_eq!(parse_temp_dc("900000"), Err(PerfError::ValueInvalid));
    assert_eq!(parse_temp_dc("hot"), Err(PerfError::ValueInvalid));
}

#[test]
fn an_interval_is_brought_to_the_nearest_choice() {
    assert_eq!(clamp_interval_ms(1000), 1000);
    assert_eq!(clamp_interval_ms(0), 500);
    assert_eq!(clamp_interval_ms(700), 500);
    assert_eq!(clamp_interval_ms(800), 1000);
    // Halfway between two choices the slower wins.
    assert_eq!(clamp_interval_ms(750), 1000);
    assert_eq!(clamp_interval_ms(1500), 2000);
    assert_eq!(clamp_interval_ms(1_000_000), 4000);
}
