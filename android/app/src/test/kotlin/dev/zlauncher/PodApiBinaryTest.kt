package dev.zlauncher

import android.content.Context
import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodHost
import androidx.compose.runtime.Composer
import androidx.compose.ui.Modifier
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.reflect.Modifier as JvmModifier

/**
 * The Pod API keeps working for a Pod built against an older version of it (`docs/spec/pods.md` §9): every interface
 * method with a body in Kotlin is a JVM default method. With Kotlin's DefaultImpls form, a method added later is
 * abstract on the JVM, and calling it on such a Pod fails with AbstractMethodError (as `Pod.slots(Context)` did).
 */
class PodApiBinaryTest {
    @Test
    fun the_slots_with_a_context_have_a_body_a_pod_built_before_them_gets() {
        val method = Pod::class.java.getMethod("slots", Context::class.java)
        assertTrue(method.isDefault)
    }

    @Test
    fun every_method_of_the_pod_interfaces_with_a_kotlin_body_is_a_jvm_default() {
        for (type in listOf(Pod::class.java, PodHost::class.java)) {
            val impls = runCatching { Class.forName(type.name + "\$DefaultImpls") }.getOrNull() ?: continue
            // The `$default` helpers are of default arguments, not bodies.
            val withBody = impls.declaredMethods.filter { JvmModifier.isStatic(it.modifiers) && !it.name.endsWith("\$default") }
            for (m in withBody) {
                val args = m.parameterTypes.drop(1).toTypedArray()
                val declared = type.getMethod(m.name, *args)
                assertTrue("${type.simpleName}.${m.name} is abstract on the JVM", declared.isDefault)
            }
        }
    }

    /** `ButtonChip` with the button's name, as the Pods built before 28/11/2026 call it (EmuDroid 0.7.2, Mods 0.2.3). */
    @Test
    fun the_first_form_of_the_button_chip_is_still_there_for_older_pods() {
        val chrome = Class.forName("dev.zlauncher.ui.common.ChromeKt")
        val int = Int::class.javaPrimitiveType
        val args = arrayOf(String::class.java, Modifier::class.java, Float::class.javaPrimitiveType, Composer::class.java, int, int)
        assertNotNull(chrome.getMethod("ButtonChip-6a0pyJM", *args))
    }
}
