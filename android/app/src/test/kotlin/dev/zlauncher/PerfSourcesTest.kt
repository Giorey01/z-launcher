package dev.zlauncher

import dev.zlauncher.core.nativecore.PerfZone
import dev.zlauncher.perf.BatteryParts
import dev.zlauncher.perf.DeviceReadings
import dev.zlauncher.perf.PerfMath
import dev.zlauncher.perf.PerfWire
import dev.zlauncher.perf.PrivilegedReadings
import dev.zlauncher.perf.RawSample
import dev.zlauncher.perf.SystemFiles
import dev.zlauncher.perf.SystemReadingSource
import dev.zlauncher.perf.shizuku.DumpRoute
import dev.zlauncher.perf.shizuku.PerfProbe
import dev.zlauncher.perf.shizuku.SurfaceFlingerDump
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the app can read by itself. */
private class FakeDevice(
    private val failing: Boolean = false,
    private val ownMeminfo: String? = "own mem",
) : DeviceReadings {
    /** Times the app's own files were read. */
    var filesRead = 0

    override fun battery(): BatteryParts = if (failing) error("no battery") else BatteryParts(-500, 4000, 310)

    override fun headroomMilli(): Int? = if (failing) error("no power service") else 800

    override fun files(maxZones: Int): RawSample {
        check(!failing)
        filesRead++
        return RawSample(meminfo = ownMeminfo, cpuFreqsKhz = listOf("300000\n", null), zones = listOf("cpu" to "40000"))
    }

    override fun meminfoFallback(): String? = "fallback mem"
}

/** A reader with the rights of the shell, or one that is gone. */
private class FakeRemote(private val answer: () -> RawSample?, private val list: String? = "list") : PrivilegedReadings {
    override fun layers(): String? = list

    override fun sample(layer: String?, maxZones: Int): RawSample? = answer()
}

/** A route that answers from a script and counts how often it was asked. */
private class ScriptRoute(override val name: String, private val answer: () -> String?) : DumpRoute {
    /** Times it was asked. */
    var asked = 0

    override fun dump(args: List<String>): String? {
        asked++
        return answer()
    }
}

/** The merge of the app's own readings with Shizuku's, the wire form between the processes, the files and the dump routes. */
class PerfSourcesTest {
    /** The source over [device] and [remote], with the tests' pacing. */
    private fun source(device: DeviceReadings, remote: PrivilegedReadings?) = SystemReadingSource(device, remote, testPlan())

    /** Without Shizuku the reading has the battery, the files the app could read and no frames. */
    @Test
    fun withoutShizukuTheAppReadsWhatItCan() {
        val reading = source(FakeDevice(), null).read(2_500L, "ignored")
        assertEquals(2_500u, reading.tMs)
        assertNull(reading.latency)
        assertNull(reading.layer)
        assertNull(reading.procStat)
        assertEquals("own mem", reading.meminfo)
        assertEquals(listOf<String?>("300000\n", null), reading.cpuFreqsKhz)
        assertEquals(listOf(PerfZone(kind = "cpu", temp = "40000")), reading.thermal)
        assertEquals(listOf(-500, 4000, 310, 800), listOf(reading.batteryMa, reading.batteryMv, reading.batteryTempDc, reading.thermalHeadroomMilli))
    }

    /** With Shizuku its texts win and the app's own files are not read again. */
    @Test
    fun shizukuTextsWin() {
        val device = FakeDevice()
        val sample = RawSample(latency = "lat", procStat = "ps", meminfo = "remote mem", gpuBusy = "47", cpuFreqsKhz = listOf("1"))
        val reading = source(device, FakeRemote(answer = { sample })).read(0L, "SurfaceView[x]")
        assertEquals(
            listOf("lat", "SurfaceView[x]", "ps", "remote mem", "47"),
            listOf(reading.latency, reading.layer, reading.procStat, reading.meminfo, reading.gpuBusy),
        )
        assertEquals(0, device.filesRead)
        assertEquals(-500, reading.batteryMa)
    }

    /** A reader that is gone, or that throws, leaves the app's own readings and no frames. */
    @Test
    fun aLostReaderFallsBackToTheAppsOwnFiles() {
        for (remote in listOf(FakeRemote(answer = { null }), FakeRemote(answer = { error("binder died") }))) {
            val reading = source(FakeDevice(), remote).read(0L, "L")
            assertNull(reading.latency)
            assertNull("no latency, so no layer either", reading.layer)
            assertEquals("own mem", reading.meminfo)
        }
    }

    /** Everything failing still gives a reading; memory then comes from ActivityManager. */
    @Test
    fun everyPartFailsAlone() {
        val reading = source(FakeDevice(failing = true), null).read(7L, null)
        assertEquals("fallback mem", reading.meminfo)
        assertNull(reading.batteryMa)
        assertNull(reading.thermalHeadroomMilli)
        assertTrue(reading.thermal.isEmpty())
        assertEquals(7u, reading.tMs)
    }

    /** A file that gave no memory text is completed from ActivityManager. */
    @Test
    fun missingMeminfoComesFromTheFallback() {
        assertEquals("fallback mem", source(FakeDevice(ownMeminfo = null), null).read(0L, null).meminfo)
    }

    /** The sample crosses the wire with its gaps, and a damaged wire form is refused. */
    @Test
    fun theWireFormRoundTrips() {
        val sample = RawSample("a\nb", null, "m", "47", null, listOf("1", null, "3"), listOf("cpu" to "40000", "gpu" to "39000"))
        assertEquals(sample, PerfWire.decode(PerfWire.encode(sample)))
        assertEquals(RawSample(), PerfWire.decode(PerfWire.encode(RawSample())))
        val wire = PerfWire.encode(sample)
        assertNull("shorter than it says", PerfWire.decode(wire.copyOf(wire.size - 1).requireNoNulls()))
        assertNull("count is not a number", PerfWire.decode(Array(6) { "x" }))
        assertNull(PerfWire.decode(emptyArray()))
    }

    /** The battery current is taken as microamperes unless it is small enough to be milliamperes already. */
    @Test
    fun currentAndHeadroomAndMemoryConversions() {
        assertEquals(-2000, PerfMath.currentMa(-2_000_000))
        assertEquals(-350, PerfMath.currentMa(-350))
        assertNull(PerfMath.currentMa(Int.MIN_VALUE))
        assertNull(PerfMath.currentMa(0))
        assertEquals(850, PerfMath.headroomMilli(0.85f))
        assertNull(PerfMath.headroomMilli(Float.NaN))
        assertNull(PerfMath.headroomMilli(-1f))
        assertEquals("MemTotal: 2048 kB\nMemAvailable: 1024 kB\n", PerfMath.meminfoText(2_097_152L, 1_048_576L))
        assertNull(PerfMath.meminfoText(0L, 5L))
    }

    /** A folder made like `/` with the files of a device. */
    private fun device(): File {
        val root = Files.createTempDirectory("zl-perf-files").toFile()
        fun put(path: String, text: String) = File(root, path).apply { parentFile.mkdirs() }.writeText(text)
        put("proc/stat", "cpu 1 2 3\n")
        put("proc/meminfo", "MemTotal: 10 kB\n")
        for (core in listOf(0, 2, 10)) put("sys/devices/system/cpu/cpu$core/cpufreq/scaling_cur_freq", "${core + 1}00000\n")
        File(root, "sys/devices/system/cpu/cpu1").mkdirs()
        File(root, "sys/devices/system/cpu/cpuidle").mkdirs()
        put("sys/class/kgsl/kgsl-3d0/gpubusy", "  12 34\n")
        put("sys/class/kgsl/kgsl-3d0/devfreq/cur_freq", "587000000\n")
        put("sys/class/thermal/thermal_zone0/type", "cpu-0\n")
        put("sys/class/thermal/thermal_zone0/temp", "41000\n")
        put("sys/class/thermal/thermal_zone1/type", "no-temp\n")
        put("sys/class/thermal/thermal_zone2/type", "gpu\n")
        put("sys/class/thermal/thermal_zone2/temp", "39000\n")
        return root
    }

    /** The cores come in numeric order with a gap for the one that is off; the raw text is kept as read. */
    @Test
    fun coreFrequenciesAreByNumberWithGaps() {
        assertEquals(listOf<String?>("100000\n", null, "300000\n", "1100000\n"), SystemFiles(device()).cpuFreqs())
    }

    /** Zones with both files only, in order, cut at the limit; the GPU counters when the percentage file is missing. */
    @Test
    fun zonesAndGpuFiles() {
        val files = SystemFiles(device())
        assertEquals(listOf("cpu-0\n" to "41000\n", "gpu\n" to "39000\n"), files.zones(10))
        assertEquals(listOf("cpu-0\n" to "41000\n"), files.zones(1))
        assertEquals("  12 34\n", files.gpuBusy())
        assertEquals("587000000\n", files.gpuFreq())
    }

    /** The app is not made to try `/proc/stat` and the GPU files, which Android denies it; Shizuku reads them. */
    @Test
    fun onlyTheShellReadsStatAndGpu() {
        val files = SystemFiles(device())
        val own = files.sample(10, privileged = false)
        assertEquals(listOf(null, null), listOf(own.procStat, own.gpuBusy))
        assertEquals("MemTotal: 10 kB\n", own.meminfo)
        val shell = files.sample(10, privileged = true)
        assertEquals(listOf("cpu 1 2 3\n", "  12 34\n"), listOf(shell.procStat, shell.gpuBusy))
    }

    /** A missing, empty or blank file is absent, and so is a whole missing tree. */
    @Test
    fun unreadableFilesAreAbsent() {
        val root = Files.createTempDirectory("zl-perf-empty").toFile()
        File(root, "proc").mkdirs()
        File(root, "proc/stat").writeText(" \n")
        val files = SystemFiles(root)
        assertNull(files.text("proc/stat"))
        assertNull(files.text("proc/meminfo"))
        assertTrue(files.cpuFreqs().isEmpty())
        assertTrue(files.zones(5).isEmpty())
    }

    /** The probe puts the dump of the layer next to the files, and leaves it out without a layer. */
    @Test
    fun theProbeReadsFilesAndLatency() {
        val route = ScriptRoute("fake") { "16666666\n1 2 3\n" }
        val probe = PerfProbe(SystemFiles(device()), SurfaceFlingerDump(listOf(route)))
        assertEquals("16666666\n1 2 3\n", probe.sample("SurfaceView[x]", 10).latency)
        assertNull(probe.sample("", 10).latency)
        assertEquals("list", PerfProbe(SystemFiles(device()), SurfaceFlingerDump(listOf(ScriptRoute("fake") { "list" }))).layers())
        assertEquals("fake", probe.route())
    }

    /** The first route that answers is the one that sticks; an empty text is an answer. */
    @Test
    fun theWorkingRouteSticks() {
        val first = ScriptRoute("binder") { "" }
        val second = ScriptRoute("exec") { "never" }
        val dump = SurfaceFlingerDump(listOf(first, second))
        assertEquals("", dump.run(listOf("--list")))
        assertEquals("binder", dump.route)
        assertEquals(0, second.asked)
    }

    /** A route that fails once, by a null or by an exception, is dropped for good and the next one takes over. */
    @Test
    fun aFailingRouteIsDroppedForGood() {
        for (failure in listOf<() -> String?>({ null }, { error("no permission") })) {
            val first = ScriptRoute("binder", failure)
            val second = ScriptRoute("exec") { "text" }
            val dump = SurfaceFlingerDump(listOf(first, second))
            assertEquals("text", dump.run(listOf("--list")))
            assertEquals("text", dump.run(listOf("--list")))
            assertEquals(listOf(1, 2), listOf(first.asked, second.asked))
            assertEquals("exec", dump.route)
        }
    }

    /** When every route fails there is no text and the route says so. */
    @Test
    fun withNoRouteThereIsNoText() {
        val dump = SurfaceFlingerDump(listOf(ScriptRoute("binder") { null }, ScriptRoute("exec") { null }))
        assertNull(dump.run(listOf("--list")))
        assertEquals("none", dump.route)
        assertNull("nothing left to try", dump.run(listOf("--list")))
    }
}
