package dev.zlauncher.overlay

import android.view.View
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner

/**
 * The lifecycle and saved state that a `ComposeView` needs when it lives in a window added to the window manager and
 * not in an activity: [attachTo] puts them on the view, [start] makes the views under them live and [stop] ends them.
 * Everything runs on the main thread.
 */
class WindowViewOwner : LifecycleOwner, SavedStateRegistryOwner {
    /** The lifecycle the views follow. */
    private val registry = LifecycleRegistry(this)

    /** The controller of the saved state, which a Compose view reads once. */
    private val controller = SavedStateRegistryController.create(this)

    override val lifecycle: Lifecycle get() = registry

    override val savedStateRegistry: SavedStateRegistry get() = controller.savedStateRegistry

    /** Makes the views live: created, started and resumed. */
    fun start() {
        controller.performRestore(null)
        registry.currentState = Lifecycle.State.RESUMED
    }

    /** Ends the views: nothing may be added after this. */
    fun stop() {
        registry.currentState = Lifecycle.State.DESTROYED
    }

    /** Lets [view] and everything under it find this owner. */
    fun attachTo(view: View) {
        view.setViewTreeLifecycleOwner(this)
        view.setViewTreeSavedStateRegistryOwner(this)
    }
}
