package dev.zlauncher.pods.builtin

import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodProvider
import dev.zlauncher.pods.builtin.saves.SavesPod

/** Provider of built-in Pods (§7, RF-42, RF-50): Theme Hub, Log and Saves (RF-33). */
class BuiltinPodProvider : PodProvider {
    override fun pods(): List<Pod> = listOf(
        ThemeHubPod(),
        LogPod(),
        SavesPod(),
    )
}
