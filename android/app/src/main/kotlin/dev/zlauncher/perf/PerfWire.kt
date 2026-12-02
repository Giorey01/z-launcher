package dev.zlauncher.perf

/** Slots of the wire form before the core frequencies: latency, `/proc/stat`, meminfo, GPU busy, GPU frequency, core count. */
private const val FIXED_SLOTS = 6

/**
 * The form a [RawSample] takes on the AIDL link to the privileged service: one array of texts, so the call needs no
 * parcelable class. Slots 0 to 4 are the latency, `/proc/stat`, meminfo, GPU busy and GPU frequency; slot 5 the number of
 * cores `n`; then the `n` core frequencies; then the number of zones `z`; then `z` pairs of type and temperature. A text
 * that could not be read is the empty text on the wire and `null` at both ends.
 */
object PerfWire {
    /** The wire form of [sample]. */
    fun encode(sample: RawSample): Array<String> {
        val out = ArrayList<String>()
        out += sample.latency.orEmpty()
        out += sample.procStat.orEmpty()
        out += sample.meminfo.orEmpty()
        out += sample.gpuBusy.orEmpty()
        out += sample.gpuFreq.orEmpty()
        out += sample.cpuFreqsKhz.size.toString()
        sample.cpuFreqsKhz.forEach { out += it.orEmpty() }
        out += sample.zones.size.toString()
        sample.zones.forEach {
            out += it.first
            out += it.second
        }
        return out.toTypedArray()
    }

    /** The sample a wire form carries; `null` when it is shorter than it says or its counts are not numbers. */
    fun decode(wire: Array<String>): RawSample? = wire.countAt(FIXED_SLOTS - 1)?.let { cores ->
        val zoneCountAt = FIXED_SLOTS + cores
        wire.countAt(zoneCountAt)
            ?.takeIf { zoneCount -> wire.size == zoneCountAt + 1 + 2 * zoneCount }
            ?.let { zoneCount -> build(wire, cores, zoneCountAt, zoneCount) }
    }

    /** The count written at [index]: `null` when it is missing, not a number or negative. */
    private fun Array<String>.countAt(index: Int): Int? = getOrNull(index)?.toIntOrNull()?.takeIf { it >= 0 }

    /** The sample of a [wire] already checked to hold [cores] frequencies and [zoneCount] zones after [zoneCountAt]. */
    private fun build(wire: Array<String>, cores: Int, zoneCountAt: Int, zoneCount: Int): RawSample =
        RawSample(
            latency = wire[0].ifEmpty { null },
            procStat = wire[1].ifEmpty { null },
            meminfo = wire[2].ifEmpty { null },
            gpuBusy = wire[3].ifEmpty { null },
            gpuFreq = wire[4].ifEmpty { null },
            cpuFreqsKhz = (0 until cores).map { wire[FIXED_SLOTS + it].ifEmpty { null } },
            zones = (0 until zoneCount).map { wire[zoneCountAt + 1 + 2 * it] to wire[zoneCountAt + 2 + 2 * it] },
        )
}
