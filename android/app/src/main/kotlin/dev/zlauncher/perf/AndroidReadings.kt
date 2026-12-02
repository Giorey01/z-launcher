package dev.zlauncher.perf

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager

/** The "no value" the battery intent's extras are asked to answer. */
private const val ABSENT = Int.MIN_VALUE

/**
 * What the launcher reads without Shizuku (`docs/spec/perf.md` section 2): the battery through [BatteryManager] and its
 * sticky broadcast, Android's thermal headroom, the memory through `ActivityManager` when `/proc/meminfo` is denied, and the
 * files of `/proc` and `/sys` that happen to be readable. Every read that fails is absent.
 */
class AndroidReadings(private val context: Context, private val files: SystemFiles = SystemFiles()) : DeviceReadings {
    /** The battery service. */
    private val batteryManager = context.getSystemService(BatteryManager::class.java)

    /** The power service, for the thermal headroom. */
    private val power = context.getSystemService(PowerManager::class.java)

    /** The activity service, for the memory numbers. */
    private val activity = context.getSystemService(ActivityManager::class.java)

    override fun battery(): BatteryParts {
        val current = batteryManager?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW)?.let(PerfMath::currentMa)
        val sticky = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val mv = sticky?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, ABSENT)?.takeIf { it > 0 }
        val temp = sticky?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, ABSENT)?.takeIf { it != ABSENT }
        return BatteryParts(current, mv, temp)
    }

    override fun headroomMilli(): Int? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) power?.getThermalHeadroom(0)?.let(PerfMath::headroomMilli) else null

    override fun files(maxZones: Int): RawSample = files.sample(maxZones, privileged = false)

    override fun meminfoFallback(): String? {
        val info = ActivityManager.MemoryInfo()
        activity?.getMemoryInfo(info)
        return PerfMath.meminfoText(info.totalMem, info.availMem)
    }
}
