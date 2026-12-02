package dev.zlauncher.perf.shizuku

import android.os.IBinder
import android.os.ParcelFileDescriptor
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** Longest a dump is waited for, in milliseconds. */
private const val DUMP_TIMEOUT_MS = 3_000L

/** Name SurfaceFlinger is registered under in the service manager. */
private const val SURFACE_FLINGER = "SurfaceFlinger"

/** One way to get the output of `dumpsys SurfaceFlinger <args>`. */
interface DumpRoute {
    /** What the route is called, for the diagnostics (`binder`, `exec`). */
    val name: String

    /** The output of the dump; `null` when the route itself failed (not when the output is empty). */
    fun dump(args: List<String>): String?
}

/**
 * Gets the dumps of SurfaceFlinger through the first route that works and sticks to it (`docs/spec/perf.md` section 3). A
 * route that fails once is dropped for the life of the process: the preferred route is the binder (no process is started for a
 * reading), the fallback runs `dumpsys` as a command. An empty output is a legitimate answer and does not trigger the fallback.
 */
class SurfaceFlingerDump(routes: List<DumpRoute>) {
    /** The routes still in use, preferred first. */
    private val live = routes.toMutableList()

    /** The name of the route that gave the last answer, `none` before one did or when all failed. */
    @Volatile
    var route: String = "none"
        private set

    /** The output of `dumpsys SurfaceFlinger [args]`, `null` when every route failed. */
    @Synchronized
    fun run(args: List<String>): String? {
        while (live.isNotEmpty()) {
            val first = live.first()
            val text = runCatching { first.dump(args) }.getOrNull()
            if (text != null) {
                route = first.name
                return text
            }
            live.removeAt(0)
        }
        route = "none"
        return null
    }
}

/**
 * The dump through the binder of SurfaceFlinger: the service manager's `getService` (hidden API, by reflection) and
 * `IBinder.dump` into a pipe, which is what `dumpsys` itself does. It needs the DUMP permission, which the shell (the
 * process Shizuku starts) has; no process is started.
 */
class BinderDumpRoute : DumpRoute {
    override val name: String = "binder"

    /** Reads the pipe while the service writes to it, so a long dump cannot fill the pipe and block. */
    private val reader = Executors.newSingleThreadExecutor()

    /** The binder, found on first use. */
    private var binder: IBinder? = null

    override fun dump(args: List<String>): String? {
        val target = binder ?: lookup()?.also { binder = it } ?: return null
        val pipe = ParcelFileDescriptor.createPipe()
        val future = reader.submit(Callable { ParcelFileDescriptor.AutoCloseInputStream(pipe[0]).use { it.readBytes().toString(Charsets.UTF_8) } })
        try {
            target.dump(pipe[1].fileDescriptor, args.toTypedArray())
        } finally {
            pipe[1].close()
        }
        return future.get(DUMP_TIMEOUT_MS, TimeUnit.MILLISECONDS)
    }

    /** SurfaceFlinger's binder from `ServiceManager.getService`, `null` when it cannot be reached. */
    private fun lookup(): IBinder? = runCatching {
        Class.forName("android.os.ServiceManager").getMethod("getService", String::class.java).invoke(null, SURFACE_FLINGER) as? IBinder
    }.getOrNull()
}

/** The dump by running `dumpsys` as a command: the fallback, since it starts a process at every reading. */
class ExecDumpRoute : DumpRoute {
    override val name: String = "exec"

    override fun dump(args: List<String>): String? {
        val process = ProcessBuilder(listOf("dumpsys", SURFACE_FLINGER) + args).redirectErrorStream(true).start()
        return try {
            process.inputStream.readBytes().toString(Charsets.UTF_8)
        } finally {
            process.destroy()
        }
    }
}
