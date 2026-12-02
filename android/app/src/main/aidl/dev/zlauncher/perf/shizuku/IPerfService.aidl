package dev.zlauncher.perf.shizuku;

/**
 * The reading service the launcher runs through Shizuku, with the rights of Shizuku's server, for the performance Pod
 * (docs/spec/perf.md). It lives in its own process, apart from the file service of the saves, and stays up for the whole
 * recording: a reading is one call that returns every raw text at once.
 */
interface IPerfService {
    /** Stops the service process (the transaction code Shizuku reserves for it). */
    void destroy() = 16777114;

    /** The output of `dumpsys SurfaceFlinger --list`, empty when it could not be had. */
    String layers() = 1;

    /**
     * One reading: the raw texts of the latency of [layer] (left out when empty), /proc/stat, /proc/meminfo, the GPU
     * files, the core frequencies and up to [maxZones] thermal zones, in the layout of PerfWire.
     */
    String[] sample(String layer, int maxZones) = 2;

    /** The way the SurfaceFlinger dumps came last: `binder`, `exec` or `none`. */
    String route() = 3;
}
