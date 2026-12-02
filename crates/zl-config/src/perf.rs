//! Tunables of the Performance Pod (RF-91..93, `docs/spec/perf.md`): how often the app samples,
//! how many recorded sessions a game keeps and the ceilings that keep one recording, one block
//! of data and one stored series bounded. The facts of the system's own text formats (the length
//! of the SurfaceFlinger ring, the files under `/sys`) stay next to the parsers in `zl-perf`.

/// Sampling intervals the user can choose, in milliseconds, fastest first. Half a second gives a
/// lively curve at a small cost; four seconds is for long sessions on a battery. Four steps are
/// enough to tell apart and keep the settings page to one row of choices.
pub const SAMPLE_INTERVAL_CHOICES_MS: [u32; 4] = [500, 1_000, 2_000, 4_000];

/// Interval used until the user picks one. One second reads naturally as "per second" and costs
/// well under 1% of the game's frame rate: one `dumpsys` call and a few small file reads.
pub const SAMPLE_INTERVAL_DEFAULT_MS: u32 = 1_000;

/// Recorded sessions kept for each game; recording a new one prunes the oldest beyond this. Twenty
/// is enough to compare a setting before and after a change and keeps the table small.
pub const KEEP_RUNS_PER_GAME: usize = 20;

/// Longest recording, in seconds. Six hours is longer than any play session of a handheld on its
/// battery; a recording that reaches it stops accepting data (the app sees the code and closes it).
pub const MAX_RUN_SECS: u32 = 6 * 3_600;

/// Most samples in one recording: the longest recording at the fastest interval.
/// (6 h at 500 ms is 43 200; a little more is allowed for readings that arrive early.)
pub const MAX_SAMPLES_PER_RUN: usize = 45_000;

/// Most readings the app may hand to the core in one block. A block is what the app sends after
/// buffering for a while; the limit keeps one call from holding the core for long.
pub const MAX_READINGS_PER_BLOCK: usize = 240;

/// Most frames one reading may bring (the compositor keeps 127; a bigger number means the text is
/// not what it should be and the reading is rejected rather than trusted).
pub const MAX_FRAMES_PER_READING: usize = 512;

/// A gap between two presented frames longer than this many milliseconds is not a frame time but
/// a pause (loading, a menu that stopped drawing, the screen off): it is left out of the frame
/// statistics and counted as ignored.
pub const MAX_FRAME_TIME_MS: u32 = 1_000;

/// Largest stored series, in bytes. A two-hour recording at the fastest interval with every value
/// present stays far below it (see the size test of `zl-perf`); a bigger blob is refused on write.
pub const MAX_BLOB_BYTES: usize = 2 * 1024 * 1024;

/// Largest series after decompression, in bytes. Bounds what a damaged or hostile blob can
/// expand to; a full six-hour recording needs about a fifth of it.
pub const MAX_DECODED_BYTES: usize = 24 * 1024 * 1024;

/// Seconds between two checkpoints of a running recording, which write the series so far. A
/// crash or a killed app loses at most this much; between checkpoints nothing touches the
/// database, so the game is not slowed.
pub const CHECKPOINT_SECS: u32 = 60;

/// Most points of a series handed to a graph, whatever the caller asks for. A phone-sized graph
/// cannot show more columns than this, so a longer series is reduced (`zl_perf::graph_points`).
pub const MAX_GRAPH_POINTS: usize = 600;

/// Samples a live (not recorded) view keeps in memory for the curve of the last minutes.
pub const LIVE_WINDOW_SAMPLES: usize = 240;

/// Percentile, in per mille of the frames, of the "1% low" statistic.
pub const LOW_1_PERMILLE: u32 = 10;

/// Percentile, in per mille of the frames, of the "0.1% low" statistic.
pub const LOW_01_PERMILLE: u32 = 1;

/// Seconds a recording may start before or end after a play session and still be linked to it.
pub const SESSION_LINK_GRACE_SECS: i64 = 120;

/// Readings the app gathers before handing them to the core in one call while nobody watches the
/// live view. Ten keeps the calls to the core to one every ten intervals; the core only computes
/// in memory on each, but fewer, larger calls cost less than many small ones.
pub const SAMPLER_BLOCK_READINGS: u32 = 10;

/// Longest the app holds readings before handing them over, milliseconds, whatever the interval:
/// at the slowest interval a block of ten would otherwise be forty seconds old.
pub const SAMPLER_BLOCK_MAX_MS: u32 = 10_000;

/// Readings per block while a live view is on screen: one, so the overlay follows each reading.
pub const SAMPLER_LIVE_BLOCK_READINGS: u32 = 1;

/// Thermal zones the app reads at each reading, at most. Phones list dozens; the first ones carry
/// the CPU, GPU and skin temperatures and the rest only cost file reads.
pub const SAMPLER_MAX_THERMAL_ZONES: u32 = 48;

/// Readings in a row without frames from the chosen layer before the app asks SurfaceFlinger for
/// the list of layers again: the game recreated its surface.
pub const SAMPLER_LAYER_GONE_AFTER: u32 = 3;

/// Readings to wait before the first new try when no layer of the game is found yet (the game
/// has not drawn its first frame), and the longest wait the doubling reaches. The layer list is the
/// heaviest call of the sampler, so it is asked rarely while the game loads.
pub const SAMPLER_LAYER_RETRY_MIN: u32 = 2;

/// Longest wait between two asks for the layer list, in readings.
pub const SAMPLER_LAYER_RETRY_MAX: u32 = 16;

/// Individual frame times the live view keeps for the stutter graph. Three hundred is five
/// seconds at 60 fps and as wide as a phone-sized graph can draw without merging columns; it is
/// kept in memory only and never written to the database.
pub const RECENT_FRAMES: usize = 300;

/// A frame is a hitch when it took more than this percentage of the median of the frames just
/// before it. Twice the median is where a single frame is clearly seen as a stutter.
pub const HITCH_FACTOR_PERCENT: u32 = 200;

/// A hitch also takes at least this many milliseconds. At 120 fps twice the median is only 17 ms,
/// which nobody sees; 25 ms is three dropped frames at 120 Hz and one and a half at 60 Hz.
pub const HITCH_MIN_MS: u32 = 25;

/// Frames before the one judged that the median is taken over. Thirty is half a second at 60 fps:
/// short enough to follow a change of rhythm, long enough that one bad frame does not move it.
pub const HITCH_MEDIAN_FRAMES: usize = 30;

/// Frames that must be known before any is judged: a median of two or three frames says nothing.
pub const HITCH_MIN_HISTORY: usize = 8;

/// The lowest detail level of the performance overlay: frame rate only.
pub const LEVEL_MIN: u32 = 1;

/// The highest detail level: everything the overlay can show.
pub const LEVEL_MAX: u32 = 4;

/// The level used until the user picks one: frame rate and the frame-time graph.
pub const LEVEL_DEFAULT: u32 = 2;

/// Frames the live ring must hold before it gives a "1% low". With fewer than a hundred frames the
/// 1% rank is the single slowest frame, which is a maximum and not a percentile; the live view
/// leaves the figure out until the ring is large enough to mean something.
pub const RECENT_LOW_MIN_FRAMES: usize = 100;
