package dev.zlauncher.pods.builtin

import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodProvider
import dev.zlauncher.pods.builtin.captures.CapturesPod
import dev.zlauncher.pods.builtin.perf.PerfPod
import dev.zlauncher.pods.builtin.saves.SavesPod

/** Provider of built-in Pods (§7, RF-42, RF-50, RF-32, RF-33): Theme Hub, Log, Achievements, Saves, Captures (RF-66) and Performance (RF-91, RF-93). */
class BuiltinPodProvider : PodProvider {
    override fun pods(): List<Pod> = listOf(
        ThemeHubPod(),
        LogPod(),
        AchievementsPod(),
        SavesPod(),
        CapturesPod(),
        PerfPod(),
    )
}
