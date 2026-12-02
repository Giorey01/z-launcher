//! Repository: recorded performance sessions and the games recorded every time (RF-91,
//! `docs/spec/perf.md`). The series is an opaque blob here; `zl-perf` reads and writes it.

use rusqlite::{params, OptionalExtension, Row};

use crate::db::Db;
use crate::error::DbError;

/// A recording to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewPerfRun {
    /// The game.
    pub game_id: i64,
    /// Start, Unix seconds.
    pub started_at: i64,
    /// Sampling interval, milliseconds.
    pub interval_ms: i64,
    /// Whether Shizuku gave the frame data.
    pub shizuku: bool,
}

/// What a checkpoint or the close of a recording writes.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfSave<'a> {
    /// End (or last sample) time, Unix seconds.
    pub ended_at: i64,
    /// The recording was closed.
    pub complete: bool,
    /// Samples in the series.
    pub samples: i64,
    /// Frames counted.
    pub frames: i64,
    /// Mean frame rate.
    pub fps_avg: Option<f64>,
    /// 1% low frame rate.
    pub fps_low1: Option<f64>,
    /// 0.1% low frame rate.
    pub fps_low01: Option<f64>,
    /// Slowest frame, milliseconds.
    pub frame_time_max_ms: Option<f64>,
    /// Mean power drawn, mW.
    pub power_avg_mw: Option<f64>,
    /// Highest temperature of any zone, degrees Celsius.
    pub temp_max_c: Option<f64>,
    /// Mean CPU load, percent.
    pub cpu_load_avg_pct: Option<f64>,
    /// Mean GPU load, percent.
    pub gpu_load_avg_pct: Option<f64>,
    /// Frames that were hitches; absent when the series has no frames.
    pub hitches: Option<i64>,
    /// The stored series.
    pub data: &'a [u8],
}

/// A recording as listed: everything but the series.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfRunRow {
    /// Row id.
    pub id: i64,
    /// The game.
    pub game_id: i64,
    /// The play session it was linked to, if any.
    pub session_id: Option<i64>,
    /// Start, Unix seconds.
    pub started_at: i64,
    /// End, Unix seconds.
    pub ended_at: i64,
    /// Sampling interval, milliseconds.
    pub interval_ms: i64,
    /// Whether Shizuku gave the frame data.
    pub shizuku: bool,
    /// The recording was closed; false for one that was interrupted.
    pub complete: bool,
    /// Samples in the series.
    pub samples: i64,
    /// Frames counted.
    pub frames: i64,
    /// Mean frame rate.
    pub fps_avg: Option<f64>,
    /// 1% low frame rate.
    pub fps_low1: Option<f64>,
    /// 0.1% low frame rate.
    pub fps_low01: Option<f64>,
    /// Slowest frame, milliseconds.
    pub frame_time_max_ms: Option<f64>,
    /// Mean power drawn, mW.
    pub power_avg_mw: Option<f64>,
    /// Highest temperature of any zone, degrees Celsius.
    pub temp_max_c: Option<f64>,
    /// Mean CPU load, percent.
    pub cpu_load_avg_pct: Option<f64>,
    /// Mean GPU load, percent.
    pub gpu_load_avg_pct: Option<f64>,
    /// Frames that were hitches; absent for older recordings and those without frames.
    pub hitches: Option<i64>,
}

/// Columns of [`PerfRunRow`] in the order [`run_from_row`] reads them.
const RUN_COLUMNS: &str = "id, game_id, session_id, started_at, ended_at, interval_ms, shizuku, \
     complete, samples, frames, fps_avg, fps_low1, fps_low01, frame_time_max_ms, power_avg_mw, \
     temp_max_c, cpu_load_avg_pct, gpu_load_avg_pct, hitches";

/// Maps a row selected with [`RUN_COLUMNS`].
fn run_from_row(r: &Row<'_>) -> rusqlite::Result<PerfRunRow> {
    Ok(PerfRunRow {
        id: r.get(0)?,
        game_id: r.get(1)?,
        session_id: r.get(2)?,
        started_at: r.get(3)?,
        ended_at: r.get(4)?,
        interval_ms: r.get(5)?,
        shizuku: r.get(6)?,
        complete: r.get(7)?,
        samples: r.get(8)?,
        frames: r.get(9)?,
        fps_avg: r.get(10)?,
        fps_low1: r.get(11)?,
        fps_low01: r.get(12)?,
        frame_time_max_ms: r.get(13)?,
        power_avg_mw: r.get(14)?,
        temp_max_c: r.get(15)?,
        cpu_load_avg_pct: r.get(16)?,
        gpu_load_avg_pct: r.get(17)?,
        hitches: r.get(18)?,
    })
}

impl Db {
    /// Starts a recording: an incomplete row with an empty series; its id.
    pub fn add_perf_run(&self, run: &NewPerfRun) -> Result<i64, DbError> {
        self.conn.execute(
            "INSERT INTO perf_runs (game_id, started_at, ended_at, interval_ms, shizuku, data)
             VALUES (?1, ?2, ?2, ?3, ?4, x'')",
            params![run.game_id, run.started_at, run.interval_ms, run.shizuku],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Writes the series and the summary of a recording, at a checkpoint or at the close.
    /// `false` when the row is gone (the recording was deleted meanwhile).
    pub fn save_perf_run(&self, id: i64, save: &PerfSave<'_>) -> Result<bool, DbError> {
        let changed = self.conn.execute(
            "UPDATE perf_runs SET ended_at = ?2, complete = ?3, samples = ?4, frames = ?5,
                 fps_avg = ?6, fps_low1 = ?7, fps_low01 = ?8, frame_time_max_ms = ?9,
                 power_avg_mw = ?10, temp_max_c = ?11, cpu_load_avg_pct = ?12,
                 gpu_load_avg_pct = ?13, data = ?14, hitches = ?15
             WHERE id = ?1",
            params![
                id,
                save.ended_at,
                save.complete,
                save.samples,
                save.frames,
                save.fps_avg,
                save.fps_low1,
                save.fps_low01,
                save.frame_time_max_ms,
                save.power_avg_mw,
                save.temp_max_c,
                save.cpu_load_avg_pct,
                save.gpu_load_avg_pct,
                save.data,
                save.hitches
            ],
        )?;
        Ok(changed > 0)
    }

    /// One recording, without its series.
    pub fn perf_run(&self, id: i64) -> Result<Option<PerfRunRow>, DbError> {
        let sql = format!("SELECT {RUN_COLUMNS} FROM perf_runs WHERE id = ?1");
        Ok(self
            .conn
            .query_row(&sql, params![id], run_from_row)
            .optional()?)
    }

    /// The stored series of a recording; `None` when there is no such recording.
    pub fn perf_run_data(&self, id: i64) -> Result<Option<Vec<u8>>, DbError> {
        Ok(self
            .conn
            .query_row(
                "SELECT data FROM perf_runs WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// The recordings of a game, newest first.
    pub fn game_perf_runs(&self, game_id: i64) -> Result<Vec<PerfRunRow>, DbError> {
        let sql = format!(
            "SELECT {RUN_COLUMNS} FROM perf_runs WHERE game_id = ?1
             ORDER BY started_at DESC, id DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![game_id], run_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Deletes a recording. `false` when there is none.
    pub fn delete_perf_run(&self, id: i64) -> Result<bool, DbError> {
        let n = self
            .conn
            .execute("DELETE FROM perf_runs WHERE id = ?1", params![id])?;
        Ok(n > 0)
    }

    /// Keeps the `keep` newest recordings of a game and deletes the rest; how many went.
    pub fn prune_perf_runs(&self, game_id: i64, keep: usize) -> Result<u64, DbError> {
        let n = self.conn.execute(
            "DELETE FROM perf_runs WHERE game_id = ?1 AND id NOT IN (
                 SELECT id FROM perf_runs WHERE game_id = ?1
                 ORDER BY started_at DESC, id DESC LIMIT ?2)",
            params![game_id, i64::try_from(keep).unwrap_or(i64::MAX)],
        )?;
        Ok(n as u64)
    }

    /// Links a recording to a play session, or unlinks it with `None`.
    pub fn set_perf_run_session(&self, id: i64, session_id: Option<i64>) -> Result<bool, DbError> {
        let n = self.conn.execute(
            "UPDATE perf_runs SET session_id = ?2 WHERE id = ?1",
            params![id, session_id],
        )?;
        Ok(n > 0)
    }

    /// Whether the game is recorded every time it runs.
    pub fn perf_game_always(&self, game_id: i64) -> Result<bool, DbError> {
        let always: Option<bool> = self
            .conn
            .query_row(
                "SELECT always FROM perf_games WHERE game_id = ?1",
                params![game_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(always.unwrap_or(false))
    }

    /// Records a game every time it runs, or stops doing so. The row of a game turned off goes.
    pub fn set_perf_game_always(&self, game_id: i64, always: bool) -> Result<(), DbError> {
        if always {
            self.conn.execute(
                "INSERT INTO perf_games (game_id, always) VALUES (?1, 1)
                 ON CONFLICT(game_id) DO UPDATE SET always = 1",
                params![game_id],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM perf_games WHERE game_id = ?1",
                params![game_id],
            )?;
        }
        Ok(())
    }

    /// The games recorded every time they run.
    pub fn perf_always_games(&self) -> Result<Vec<i64>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT game_id FROM perf_games WHERE always = 1 ORDER BY game_id")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
