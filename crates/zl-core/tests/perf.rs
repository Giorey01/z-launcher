//! The Performance Pod's service: recordings pushed in blocks, checkpoints, the close with its
//! summary, pruning, the link to the play session, statistics, graph, comparison, the live view
//! and the exclusion from backups.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use zl_config::perf as cfg;
use zl_core::BackupObserver;
use zl_core::{
    perf_clamp_interval_ms, perf_pick_layer, BackupKind, BackupPlan, CoreError, PerfMetric,
    PerfReading, PerfStart, RestorePlan, Service,
};
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// An observer that says nothing and never stops.
fn silent() -> BackupObserver {
    Arc::new(zl_backup::Silent)
}

/// The text of a file of `fixtures/perf`.
fn fixture(name: &str) -> Result<String, Box<dyn Error>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/perf")
        .join(name);
    Ok(fs::read_to_string(path)?)
}

/// A service over a library of two GBA games; their ids.
fn setup(dir: &Path) -> Result<(Service, i64, i64), Box<dyn Error>> {
    let roms = dir.join("Games/gba");
    fs::create_dir_all(&roms)?;
    fs::write(roms.join("Alpha.gba"), b"a")?;
    fs::write(roms.join("Beta.gba"), b"b")?;
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("Games").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let games = svc.games(Some("gba"))?;
    let id = |t: &str| games.iter().find(|g| g.title.contains(t)).map(|g| g.id);
    Ok((
        svc,
        id("Alpha").ok_or("no alpha")?,
        id("Beta").ok_or("no beta")?,
    ))
}

/// A recording of `game` started at `at`, with the frame data of Shizuku.
fn recording(game: i64, at: i64) -> PerfStart {
    PerfStart {
        game_id: Some(game),
        interval_ms: 1000,
        shizuku: true,
        started_at: at,
        record: true,
    }
}

/// A reading with the frames of a fixture and the battery numbers.
fn reading(t_ms: u32, latency: &str, stat: &str) -> Result<PerfReading, Box<dyn Error>> {
    Ok(PerfReading {
        t_ms,
        layer: Some("SurfaceView[game]@0(BLAST)#0".into()),
        latency: Some(fixture(latency)?),
        proc_stat: Some(fixture(stat)?),
        gpu_busy: Some(fixture("gpu_busy_percentage.txt")?),
        battery_ma: Some(-2000),
        battery_mv: Some(4000),
        ..PerfReading::default()
    })
}

/// A reading with the battery only, at `t_ms`.
fn battery(t_ms: u32) -> PerfReading {
    PerfReading {
        t_ms,
        battery_ma: Some(-1000),
        battery_mv: Some(4000),
        ..PerfReading::default()
    }
}

/// Three readings of the fixture sequence, one second apart.
fn block() -> Result<Vec<PerfReading>, Box<dyn Error>> {
    Ok(vec![
        reading(0, "latency_seq_1.txt", "proc_stat_a.txt")?,
        reading(1000, "latency_seq_2.txt", "proc_stat_b.txt")?,
        reading(2000, "latency_seq_3.txt", "proc_stat_b.txt")?,
    ])
}

/// The summary the database holds for a run, read with a second connection.
fn stored_samples(dir: &Path, run: i64) -> Result<i64, Box<dyn Error>> {
    let conn = rusqlite::Connection::open(dir.join("data/library.db"))?;
    Ok(
        conn.query_row("SELECT samples FROM perf_runs WHERE id = ?1", [run], |r| {
            r.get(0)
        })?,
    )
}

#[test]
fn a_recording_runs_from_start_to_statistics() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let handle = svc.perf_start(&recording(alpha, 10_000))?;
    let push = svc.perf_push(handle, &block()?)?;
    assert_eq!((push.accepted, push.full), (3, false));
    assert!(push.issues.is_empty(), "{:?}", push.issues);
    let last = push.last.ok_or("no last")?;
    let value = |m: PerfMetric| last.values.iter().find(|v| v.metric == m).map(|v| v.value);
    assert_eq!(last.t_ms, 2000);
    assert!(value(PerfMetric::Fps).is_some_and(|f| (55.0..62.0).contains(&f)));
    assert_eq!(value(PerfMetric::PowerMw), Some(8000.0));
    assert_eq!(value(PerfMetric::GpuLoadPct), Some(47.0));
    assert_eq!(value(PerfMetric::TempCpu), None, "absent, not zero");

    let info = svc.perf_stop(handle, 10_003)?.ok_or("no run")?;
    assert!(info.complete && info.shizuku);
    assert_eq!(
        (info.game_id, info.started_at, info.ended_at),
        (alpha, 10_000, 10_003)
    );
    assert_eq!(
        (info.samples, info.frames, info.interval_ms),
        (3, 120, 1000)
    );
    assert!(info.fps_avg.is_some_and(|f| (55.0..62.0).contains(&f)));
    assert!(
        info.fps_low1.is_some_and(|l| l < 40.0),
        "{:?}",
        info.fps_low1
    );
    assert_eq!(info.power_avg_mw, Some(8000.0));
    assert_eq!(info.cpu_load_avg_pct, Some(16.6));

    assert_eq!(svc.perf_runs(alpha)?, vec![info.clone()]);
    let stats = svc.perf_run_stats(info.id)?;
    assert_eq!(
        (stats.samples, stats.duration_ms, stats.frames.frames),
        (3, 2000, 120)
    );
    let series = svc.perf_run_series(info.id, 100)?;
    assert_eq!(series.points.len(), 3);
    assert_eq!(series.metrics.len(), series.points[0].values.len());
    assert_eq!(series.interval_ms, 1000);
    assert_eq!(svc.perf_run_series(info.id, 2)?.points.len(), 2);
    Ok(())
}

#[test]
fn nothing_is_written_until_a_checkpoint_or_the_close() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let handle = svc.perf_start(&recording(alpha, 1_000))?;
    let id = svc.perf_runs(alpha)?[0].id;
    // 50 s of samples, one block: no write yet.
    let first: Vec<PerfReading> = (0..50).map(|i| battery(i * 1000)).collect();
    svc.perf_push(handle, &first)?;
    assert_eq!(stored_samples(dir.path(), id)?, 0);
    // Past the checkpoint interval the series is saved, the recording still open.
    let more: Vec<PerfReading> = (50..70).map(|i| battery(i * 1000)).collect();
    svc.perf_push(handle, &more)?;
    assert_eq!(stored_samples(dir.path(), id)?, 70);
    let open = &svc.perf_runs(alpha)?[0];
    assert!(!open.complete);
    assert_eq!(svc.perf_run_stats(id)?.samples, 70);
    // The app is killed: nobody closes it. What was saved is still there, marked interrupted.
    drop(svc);
    let again = Service::open(&dir.path().join("data"))?;
    let kept = &again.perf_runs(alpha)?[0];
    assert!(!kept.complete && kept.samples == 70);
    assert_eq!(again.perf_run_stats(id)?.duration_ms, 69_000);
    Ok(())
}

#[test]
fn a_live_view_keeps_a_window_and_stores_nothing() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let live = PerfStart {
        game_id: Some(alpha),
        record: false,
        ..recording(alpha, 1_000)
    };
    let handle = svc.perf_start(&live)?;
    for chunk in 0..3u32 {
        let readings: Vec<PerfReading> =
            (0..200).map(|i| battery((chunk * 200 + i) * 500)).collect();
        svc.perf_push(handle, &readings)?;
    }
    let recent = svc.perf_recent(handle, 1000)?;
    assert_eq!(
        recent.points.len(),
        cfg::LIVE_WINDOW_SAMPLES.min(cfg::MAX_GRAPH_POINTS)
    );
    assert_eq!(recent.interval_ms, 1000);
    assert_eq!(svc.perf_recent(handle, 10)?.points.len(), 10);
    assert!(svc.perf_stop(handle, 2_000)?.is_none());
    assert!(svc.perf_runs(alpha)?.is_empty());
    assert_eq!(svc.perf_stop(handle, 2_000), Err(CoreError::NotFound));
    Ok(())
}

#[test]
fn a_recording_without_a_sample_is_not_kept() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let handle = svc.perf_start(&recording(alpha, 1_000))?;
    assert_eq!(
        svc.perf_runs(alpha)?.len(),
        1,
        "the row exists while it runs"
    );
    assert!(svc.perf_stop(handle, 1_005)?.is_none());
    assert!(svc.perf_runs(alpha)?.is_empty());
    Ok(())
}

#[test]
fn only_the_newest_recordings_of_a_game_are_kept() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, beta) = setup(dir.path())?;
    for game in [alpha, beta] {
        for i in 0..cfg::KEEP_RUNS_PER_GAME as i64 + 2 {
            let handle = svc.perf_start(&recording(game, 1_000 + i * 100))?;
            svc.perf_push(handle, &[battery(0)])?;
            svc.perf_stop(handle, 1_001 + i * 100)?;
        }
    }
    let runs = svc.perf_runs(alpha)?;
    assert_eq!(runs.len(), cfg::KEEP_RUNS_PER_GAME);
    assert_eq!(
        runs[0].started_at,
        1_000 + (cfg::KEEP_RUNS_PER_GAME as i64 + 1) * 100
    );
    assert_eq!(
        runs[runs.len() - 1].started_at,
        1_200,
        "the two oldest are gone"
    );
    assert_eq!(svc.perf_runs(beta)?.len(), cfg::KEEP_RUNS_PER_GAME);
    Ok(())
}

#[test]
fn a_recording_is_linked_to_the_play_session_it_was_made_in() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, beta) = setup(dir.path())?;
    let session = svc.add_manual_session(alpha, 100_000, 3_600)?;
    let other = svc.add_manual_session(beta, 100_000, 3_600)?;
    let run = |game: i64, at: i64| -> Result<_, Box<dyn Error>> {
        let handle = svc.perf_start(&recording(game, at))?;
        svc.perf_push(handle, &[battery(0)])?;
        Ok(svc.perf_stop(handle, at + 60)?.ok_or("no run")?)
    };
    let inside = run(alpha, 100_600)?;
    assert_eq!(inside.session_id, Some(session));
    // Just before the session starts counts, a session of another game never does.
    assert_eq!(run(alpha, 99_950)?.session_id, Some(session));
    assert_ne!(inside.session_id, Some(other));
    assert_eq!(run(alpha, 500_000)?.session_id, None);
    // A session recorded after the run is found the next time the runs are listed.
    let late = run(alpha, 900_000)?;
    assert_eq!(late.session_id, None);
    let later = svc.add_manual_session(alpha, 899_900, 600)?;
    let listed = svc.perf_runs(alpha)?;
    assert_eq!(
        listed
            .iter()
            .find(|r| r.id == late.id)
            .map(|r| r.session_id),
        Some(Some(later))
    );
    Ok(())
}

#[test]
fn two_recordings_are_compared() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let mut ids = Vec::new();
    for (i, battery_ma) in [-2000, -3000].into_iter().enumerate() {
        let handle = svc.perf_start(&recording(alpha, 1_000 + i as i64 * 100))?;
        let mut readings = block()?;
        readings
            .iter_mut()
            .for_each(|r| r.battery_ma = Some(battery_ma));
        svc.perf_push(handle, &readings)?;
        ids.push(svc.perf_stop(handle, 1_003)?.ok_or("no run")?.id);
    }
    let c = svc.perf_compare(ids[0], ids[1])?;
    let power = c
        .metrics
        .iter()
        .find(|m| m.metric == PerfMetric::PowerMw)
        .ok_or("no power")?;
    assert_eq!(power.mean.a, Some(8000.0));
    assert_eq!(power.mean.b, Some(12000.0));
    assert_eq!(power.mean.diff_pct, Some(50.0));
    // The same frames in both: no change in the frame statistics.
    assert!(c
        .frames
        .iter()
        .all(|f| f.delta.diff == Some(0.0) || f.delta.diff.is_none()));
    assert_eq!(svc.perf_compare(ids[0], 9999), Err(CoreError::NotFound));
    Ok(())
}

#[test]
fn a_full_recording_says_so_and_keeps_what_came_before() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let handle = svc.perf_start(&recording(alpha, 1_000))?;
    let end = cfg::MAX_RUN_SECS * 1000;
    let push = svc.perf_push(
        handle,
        &[battery(end - 1000), battery(end), battery(end + 1)],
    )?;
    assert_eq!((push.accepted, push.full), (2, true));
    let info = svc.perf_stop(handle, 30_000)?.ok_or("no run")?;
    assert_eq!(info.samples, 2);
    Ok(())
}

#[test]
fn bad_calls_are_refused_with_a_code() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let no_game = PerfStart {
        game_id: None,
        ..recording(alpha, 1)
    };
    assert_eq!(svc.perf_start(&no_game), Err(CoreError::InvalidInput));
    assert_eq!(
        svc.perf_start(&recording(9999, 1)),
        Err(CoreError::NotFound)
    );
    assert_eq!(svc.perf_push(77, &[]), Err(CoreError::NotFound));
    assert_eq!(svc.perf_recent(77, 10).err(), Some(CoreError::NotFound));
    let handle = svc.perf_start(&recording(alpha, 1))?;
    let too_many: Vec<PerfReading> = (0..=cfg::MAX_READINGS_PER_BLOCK as u32)
        .map(battery)
        .collect();
    assert_eq!(
        svc.perf_push(handle, &too_many),
        Err(CoreError::InvalidInput)
    );
    assert_eq!(svc.perf_run_stats(12345).err(), Some(CoreError::NotFound));
    assert_eq!(svc.perf_delete_run(12345), Err(CoreError::NotFound));
    assert_eq!(
        svc.set_perf_game_always(9999, true),
        Err(CoreError::NotFound)
    );
    Ok(())
}

#[test]
fn a_damaged_series_is_an_error_with_a_code_and_can_be_deleted() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let handle = svc.perf_start(&recording(alpha, 1_000))?;
    svc.perf_push(handle, &block()?)?;
    let id = svc.perf_stop(handle, 1_003)?.ok_or("no run")?.id;
    {
        let conn = rusqlite::Connection::open(dir.path().join("data/library.db"))?;
        let mut data: Vec<u8> =
            conn.query_row("SELECT data FROM perf_runs WHERE id = ?1", [id], |r| {
                r.get(0)
            })?;
        let middle = data.len() / 2;
        data[middle] ^= 0xff;
        conn.execute(
            "UPDATE perf_runs SET data = ?2 WHERE id = ?1",
            rusqlite::params![id, data],
        )?;
    }
    let corrupt = CoreError::Perf {
        code: "blob_corrupt".into(),
    };
    assert_eq!(svc.perf_run_stats(id).err(), Some(corrupt.clone()));
    assert_eq!(svc.perf_run_series(id, 10).err(), Some(corrupt));
    // The list still shows it (it comes from the summary) and it can be removed.
    assert_eq!(svc.perf_runs(alpha)?.len(), 1);
    svc.perf_delete_run(id)?;
    assert!(svc.perf_runs(alpha)?.is_empty());
    Ok(())
}

#[test]
fn recording_every_time_is_remembered_per_game() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, beta) = setup(dir.path())?;
    assert!(!svc.perf_game_always(alpha)?);
    svc.set_perf_game_always(alpha, true)?;
    svc.set_perf_game_always(beta, true)?;
    svc.set_perf_game_always(beta, false)?;
    assert_eq!(svc.perf_always_games()?, vec![alpha]);
    drop(svc);
    let again = Service::open(&dir.path().join("data"))?;
    assert!(again.perf_game_always(alpha)?);
    Ok(())
}

#[test]
fn helpers_for_the_app() -> Res {
    assert_eq!(perf_clamp_interval_ms(1300), 1000);
    assert_eq!(
        zl_core::perf_interval_choices(),
        vec![500, 1000, 2000, 4000]
    );
    assert_eq!(zl_core::perf_default_interval_ms(), 1000);
    let plan = zl_core::perf_sampler_plan();
    assert_eq!(plan.block_readings, cfg::SAMPLER_BLOCK_READINGS);
    assert!(plan.layer_retry_min <= plan.layer_retry_max && plan.live_block_readings >= 1);
    let layer = perf_pick_layer(&fixture("layers_list.txt")?, "com.aethersx2.android")?;
    assert!(layer.starts_with("SurfaceView[com.aethersx2.android/") && layer.contains("(BLAST)"));
    assert_eq!(
        perf_pick_layer(&fixture("layers_other_app.txt")?, "org.x.y"),
        Err(CoreError::Perf {
            code: "layer_not_found".into()
        })
    );
    Ok(())
}

#[test]
fn the_series_stay_out_of_a_backup_but_the_choice_to_record_goes() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let handle = svc.perf_start(&recording(alpha, 1_000))?;
    svc.perf_push(handle, &block()?)?;
    svc.perf_stop(handle, 1_003)?;
    svc.set_perf_game_always(alpha, true)?;
    let zip = dir.path().join("backups/b.zip");
    let plan = BackupPlan {
        dest: zip.to_string_lossy().into_owned(),
        kind: BackupKind::Manual,
        groups: vec![],
        storage_roots: vec![dir.path().join("Games").to_string_lossy().into_owned()],
        app_version: "0.2.0".into(),
    };
    svc.create_backup(&plan, &silent())?;
    assert_eq!(
        svc.perf_runs(alpha)?.len(),
        1,
        "the live database keeps its recordings"
    );

    let other = tempfile::tempdir()?;
    let (restored, _, _) = setup(other.path())?;
    let restore = RestorePlan {
        archive: zip.to_string_lossy().into_owned(),
        safety_dir: other.path().join("safety").to_string_lossy().into_owned(),
        storage_roots: vec![other.path().join("Games").to_string_lossy().into_owned()],
        app_version: "0.2.0".into(),
    };
    restored.restore_backup(&restore, &silent())?;
    assert!(restored.perf_runs(alpha)?.is_empty());
    assert!(restored.perf_game_always(alpha)?);
    Ok(())
}

/// The interval is the default until chosen, a choice is kept, and an odd value is brought to a valid one.
#[test]
fn the_interval_is_remembered_and_kept_valid() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, _, _) = setup(dir.path())?;
    assert_eq!(svc.perf_interval_ms()?, cfg::SAMPLE_INTERVAL_DEFAULT_MS);
    assert_eq!(svc.set_perf_interval_ms(2_000)?, 2_000);
    assert_eq!(svc.perf_interval_ms()?, 2_000);
    assert_eq!(svc.set_perf_interval_ms(700)?, perf_clamp_interval_ms(700));
    assert_eq!(svc.perf_interval_ms()?, perf_clamp_interval_ms(700));
    Ok(())
}

#[test]
fn the_level_is_remembered_and_kept_in_range() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, _, _) = setup(dir.path())?;
    assert_eq!(svc.perf_level()?, cfg::LEVEL_DEFAULT);
    assert_eq!(svc.set_perf_level(4)?, 4);
    assert_eq!(svc.perf_level()?, 4);
    assert_eq!(svc.set_perf_level(0)?, cfg::LEVEL_MIN);
    assert_eq!(svc.set_perf_level(9)?, cfg::LEVEL_MAX);
    assert_eq!(svc.perf_level()?, cfg::LEVEL_MAX);
    assert_eq!(zl_core::perf_level_choices(), vec![1, 2, 3, 4]);
    assert_eq!(zl_core::perf_default_level(), 2);
    assert_eq!(zl_core::perf_clamp_level(17), 4);
    Ok(())
}

#[test]
fn the_live_view_hands_out_the_recent_frame_times_and_never_stores_them() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, _) = setup(dir.path())?;
    let live = PerfStart {
        record: false,
        ..recording(alpha, 1_000)
    };
    let handle = svc.perf_start(&live)?;
    let empty = svc.perf_recent_frames(handle)?;
    assert!(empty.times_us.is_empty() && empty.refresh_us.is_none());
    // One reading per push, as the controller does while the overlay is watched.
    for (i, name) in [
        "latency_seq_1.txt",
        "latency_seq_2.txt",
        "latency_seq_3.txt",
    ]
    .into_iter()
    .enumerate()
    {
        let one = reading(i as u32 * 1000, name, "proc_stat_b.txt")?;
        svc.perf_push(handle, &[one])?;
    }
    let recent = svc.perf_recent_frames(handle)?;
    assert_eq!(
        recent.times_us.len(),
        120,
        "60 frames from each of two readings"
    );
    assert_eq!(recent.hitch_flags.len(), 120);
    assert_eq!(recent.refresh_us, Some(8_333));
    assert!(recent.times_us.iter().all(|&t| t > 0 && t < 1_000_000));
    assert!(svc.perf_stop(handle, 2_000)?.is_none());
    assert_eq!(svc.perf_recent_frames(handle), Err(CoreError::NotFound));
    assert!(svc.perf_runs(alpha)?.is_empty());
    Ok(())
}

#[test]
fn hitches_of_a_recording_reach_the_list_and_are_absent_without_frames() -> Res {
    let dir = tempfile::tempdir()?;
    let (svc, alpha, beta) = setup(dir.path())?;
    let handle = svc.perf_start(&recording(alpha, 10_000))?;
    let push = svc.perf_push(handle, &block()?)?;
    let last = push.last.ok_or("no last")?;
    assert!(last.hitches.is_some());
    let info = svc.perf_stop(handle, 10_003)?.ok_or("no run")?;
    assert_eq!(info.hitches, Some(last.hitches_total));
    assert_eq!(svc.perf_run_stats(info.id)?.frames.hitches, info.hitches);
    let series = svc.perf_run_series(info.id, 10)?;
    let marked: u32 = series.points.iter().map(|p| p.hitches).sum();
    assert_eq!(Some(marked), info.hitches);
    // Without frame data the count is absent, not zero.
    let plain = svc.perf_start(&recording(beta, 20_000))?;
    svc.perf_push(plain, &[battery(0), battery(1000)])?;
    let none = svc.perf_stop(plain, 20_002)?.ok_or("no run")?;
    assert_eq!(none.hitches, None);
    Ok(())
}
