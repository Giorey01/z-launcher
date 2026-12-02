package dev.zlauncher.pcgames

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.PcAddResult
import dev.zlauncher.core.nativecore.PcClient
import dev.zlauncher.core.nativecore.PcExecutable
import dev.zlauncher.core.nativecore.PcGameRequest
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.saves.shizuku.openShizukuApp
import dev.zlauncher.ui.settings.Category
import dev.zlauncher.ui.settings.Page
import java.io.File
import kotlinx.coroutines.launch

/** Id of the "PC" folder of the Home, the one that lists Windows and Steam games. */
const val PC_FOLDER = "pcgames"

/** What the Screen.PcBrowse screen is picking for. */
sealed interface PcPurpose {
    /** The exe (or, without the all-files access, the folder) of a game to add. */
    data object AddGame : PcPurpose

    /** The games storage folder of one client (Settings, PC). */
    data class Storage(
        /** Emulator id of the client. */
        val clientId: String,
        /** Its name, for the title. */
        val clientName: String,
    ) : PcPurpose
}

/** The step of the add flow after something was picked; no step means the browser is showing. */
sealed interface PcStep {
    /** The folder holds several executables: pick the game's. */
    data class Choose(
        /** The game folder. */
        val folder: String,
        /** The proposed title. */
        val title: String,
        /** The executables to choose from. */
        val candidates: List<PcExecutable>,
    ) : PcStep

    /** The last look before adding: title, folder, client. */
    data class Confirm(
        /** The game folder. */
        val folder: String,
        /** The exe, `null` when the folder has exactly one. */
        val exe: String?,
        /** The title to give. */
        val title: String,
        /** Installed clients that can take the game. */
        val clients: List<PcClient>,
        /** The client chosen, `null` when none can be told. */
        val client: String?,
        /** The title is being typed with the on-screen keyboard. */
        val typing: Boolean = false,
        /** The container the game runs in, for a client that uses one; starts as the client's default of the settings. */
        val container: Long? = null,
        /** The container number is being typed. */
        val editingContainer: Boolean = false,
    ) : PcStep

    /**
     * The client gives each game an id the user reads in it (GameHub Lite): nothing was placed; the screen says what to do
     * in the client and takes the id the user copies from there.
     */
    data class NeedsId(
        /** The form to go back to. */
        val form: Confirm,
        /** The exe the user has to pick in the client (absolute path), as the core named it. */
        val exe: String,
        /** The client's name. */
        val clientName: String,
        /** The package to open to reach the client. */
        val clientPackage: String,
        /** The id typed or pasted so far. */
        val clientId: String = "",
        /** The id is being typed. */
        val editing: Boolean = false,
        /** The core did not accept the last id (`bad_client_id`). */
        val bad: Boolean = false,
    ) : PcStep

    /** The core is copying or registering the game. */
    data class Working(
        /** Files the rescan looked at so far. */
        val seen: Long = 0,
    ) : PcStep

    /** The core refused; the dialog says why. */
    data class Refused(
        /** The refusal code. */
        val code: String,
        /** For `already_added`: the game that has the exe. */
        val gameId: Long?,
        /** The form to go back to. */
        val form: Confirm?,
    ) : PcStep
}

/**
 * The flow of adding a Windows game from an exe (`docs/spec/pc-games.md` §2): the browser picks an exe (or a folder),
 * the core examines it, the user confirms the title and the client, the core adds it. The rules (which exe, which client,
 * where the folder goes) live in the core; this keeps the steps and turns the answer into what the user sees.
 */
@Suppress("TooManyFunctions")
class PcAddFlow(private val app: AppViewModel) {
    /** The step on screen, `null` while the browser shows. */
    var step by mutableStateOf<PcStep?>(null)
        private set

    /** The folder the browser shows, `null` for the list of storage volumes. */
    var browseDir by mutableStateOf<File?>(null)
        private set

    /** The storage volumes the browser starts from; the screen sets them (they need a `Context`). */
    var roots: List<File> = emptyList()

    /** Opens the browser to add a game. */
    fun start() = open(PcPurpose.AddGame)

    /** Opens the browser to pick the games storage folder of the client [clientId]. */
    fun startStorage(clientId: String, clientName: String) = open(PcPurpose.Storage(clientId, clientName))

    /** Opens the browser screen for [purpose], at the list of volumes. */
    private fun open(purpose: PcPurpose) {
        step = null
        browseDir = null
        app.open(Screen.PcBrowse(purpose))
    }

    /** The browser enters [dir] (`null`: back to the list of volumes). */
    fun enter(dir: File?) {
        browseDir = dir
    }

    /** The user picked [folder] as the storage folder of [clientId]. */
    fun pickedStorage(clientId: String, folder: File) {
        app.viewModelScope.launch {
            try {
                app.zl.core.call { it.setPcStorage(clientId, folder.path) }
                leave()
                app.message = UiMessage(R.string.msg_pc_storage_set, listOf(folder.path))
                app.settings.reload()
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** The user picked the exe [exe]: its folder is the game's, unless the user moves up from it later. */
    fun pickedExe(exe: File) {
        val folder = exe.parentFile ?: return
        toConfirm(folder.path, exe.path)
    }

    /** The user picked a game folder (no exe chosen): the core says which exe it holds. */
    fun pickedFolder(folder: File) {
        app.viewModelScope.launch {
            try {
                val exam = app.zl.core.call { it.examinePcFolder(folder.path) }
                when (val code = exam.code) {
                    null -> toConfirm(folder.path, exam.executables.single().path, exam.title)
                    "ambiguous_executable" -> step = PcStep.Choose(folder.path, exam.title, exam.executables)
                    else -> refuse(code, null, null)
                }
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** The user chose one of the candidates of [PcStep.Choose]. */
    fun chose(exe: PcExecutable) {
        val open = step as? PcStep.Choose ?: return
        toConfirm(open.folder, exe.path, open.title)
    }

    /** Moves to the confirmation of [folder] with [exe]; the title is the core's cleaned folder name unless [title] is given. */
    private fun toConfirm(folder: String, exe: String?, title: String? = null) {
        app.viewModelScope.launch {
            try {
                val packages = app.zl.apps.list().map { it.packageName }
                val (name, clients, default) = app.zl.core.call {
                    Triple(title ?: it.examinePcFolder(folder).title, it.pcClients(packages), it.pcDefaultClient())
                }
                val client = pickPcClient(clients, default)
                step = PcStep.Confirm(folder, exe, name, clients, client, container = clients.firstOrNull { it.id == client }?.container)
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** The folder above the exe's becomes the game folder (the exe stood in `bin/` or the like). */
    fun useParentFolder(roots: List<File>) {
        val form = step as? PcStep.Confirm ?: return
        val parent = parentFolder(File(form.folder), roots) ?: return
        toConfirm(parent.path, form.exe, null)
    }

    /** Whether the folder of the confirmation can go one level up. */
    fun canGoUp(roots: List<File>): Boolean {
        val form = step as? PcStep.Confirm ?: return false
        return form.exe != null && parentFolder(File(form.folder), roots) != null
    }

    /** Starts or ends the typing of the title. */
    fun typing(on: Boolean) {
        (step as? PcStep.Confirm)?.let { step = it.copy(typing = on) }
    }

    /** The title typed so far. */
    fun setTitle(title: String) {
        (step as? PcStep.Confirm)?.let { step = it.copy(title = title) }
    }

    /** A on the client row: the next installed client. */
    fun nextClient() {
        val form = step as? PcStep.Confirm ?: return
        if (form.clients.isEmpty()) return
        val index = form.clients.indexOfFirst { it.id == form.client }
        val next = form.clients[(index + 1).mod(form.clients.size)]
        step = form.copy(client = next.id, container = next.container)
    }

    /** Opens or closes the typing of the container number. */
    fun editContainer(on: Boolean) {
        (step as? PcStep.Confirm)?.let { step = it.copy(editingContainer = on) }
    }

    /** The container number typed (`null`: the client's default of the settings). */
    fun setContainer(id: Long?) {
        (step as? PcStep.Confirm)?.let { step = it.copy(container = id, editingContainer = false) }
    }

    /** Adds the game: copies or moves the folder, registers it, writes its file and rescans. */
    fun confirm() {
        val form = step as? PcStep.Confirm ?: return
        add(form, null)
    }

    /** The "add" of the screen that took the client's id: asks the core again with it. */
    fun submitClientId() {
        val ask = step as? PcStep.NeedsId ?: return
        add(ask.form, ask)
    }

    /** Opens or closes the typing of the client's id. */
    fun editClientId(on: Boolean) {
        (step as? PcStep.NeedsId)?.let { step = it.copy(editing = on) }
    }

    /** The id typed or pasted (blanks are not part of an id). */
    fun setClientId(id: String) {
        (step as? PcStep.NeedsId)?.let { step = it.copy(clientId = id, editing = false, bad = false) }
    }

    /** Calls the core for [form]; [ask] is the screen of the client's id when this is its second call. */
    private fun add(form: PcStep.Confirm, ask: PcStep.NeedsId?) {
        step = PcStep.Working()
        val listener = object : ScanListener {
            override fun onEvent(event: ScanEvent) {
                if (event is ScanEvent.FilesSeen) step = PcStep.Working(event.count.toLong())
            }
        }
        val title = form.title.takeIf { it.isNotBlank() }
        val request = PcGameRequest(form.folder, form.exe, title, form.client, form.container, ask?.clientId)
        app.viewModelScope.launch {
            try {
                when (val result = app.zl.core.addPcGame(request, listener, app.zl.pcPlacement)) {
                    is PcAddResult.Added -> added(form.title)
                    is PcAddResult.Refused -> answerRefusal(result, form, ask)
                    is PcAddResult.NeedsPlacement -> refuse(PlacementCodes.MOVE_FAILED, null, form)
                }
            } catch (e: CoreException) {
                app.message = e.toMessage()
                step = ask ?: form
            }
        }
    }

    /** The game is in the library: leave the screen, say so, and read the lists again. */
    private fun added(title: String) {
        leave()
        app.message = UiMessage(R.string.msg_pc_added, listOf(title))
        app.refresh()
    }

    /**
     * A refusal that carries candidates goes back to the choice, the client's id has its own screen (the same one again, with
     * the id marked as not accepted, when [ask] was it); any other one shows its dialog.
     */
    private fun answerRefusal(result: PcAddResult.Refused, form: PcStep.Confirm, ask: PcStep.NeedsId?) {
        val client = form.clients.firstOrNull { it.id == form.client }
        when {
            result.code == "ambiguous_executable" && result.candidates.isNotEmpty() ->
                step = PcStep.Choose(form.folder, form.title, result.candidates)
            result.code == "needs_client_id" && client != null ->
                step = PcStep.NeedsId(form, result.exe ?: form.exe ?: form.folder, client.name, client.`package`)
            result.code == "bad_client_id" && ask != null -> step = ask.copy(bad = true)
            else -> refuse(result.code, result.gameId, form)
        }
    }

    /** Shows the dialog of a refusal. */
    private fun refuse(code: String, gameId: Long?, form: PcStep.Confirm?) {
        step = PcStep.Refused(code, gameId, form)
    }

    /** Closes the refusal dialog and goes back to the form (or to the browser when there was none). */
    fun dismissRefusal() {
        val refused = step as? PcStep.Refused ?: return
        step = refused.form
    }

    /** The button of the refusal dialog: what [pcRefusalAction] offers. */
    fun act() {
        val refused = step as? PcStep.Refused ?: return
        when (pcRefusalAction(refused.code)) {
            PcRefusalAction.OPEN_SETTINGS -> openSettings()
            PcRefusalAction.OPEN_GAME -> refused.gameId?.let(::openGame)
            PcRefusalAction.REQUEST_SHIZUKU -> app.zl.shizuku.requestPermission { }.also { dismissRefusal() }
            PcRefusalAction.OPEN_SHIZUKU -> openShizukuApp(app.zl).also { dismissRefusal() }
            else -> dismissRefusal()
        }
    }

    /** Leaves the add screen for Settings, Library, PC games, where the client and the folder are set. */
    fun openSettings() {
        leave()
        app.open(Screen.Settings)
        app.settings.select(Category.LIBRARY)
        app.settings.push(Page.PcGames)
    }

    /** Leaves the add screen for the Info of the game [id]. */
    private fun openGame(id: Long) {
        leave()
        app.viewModelScope.launch {
            try {
                app.zl.core.call { core -> core.games(null) }.firstOrNull { it.id == id }?.let { app.open(Screen.GameInfo(it)) }
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** Takes the add screen off the stack and forgets the step. */
    private fun leave() {
        step = null
        app.stack.removeAll { it is Screen.PcBrowse }
    }

    /**
     * B on the add screen: closes what is open on top of the browser (typing, a refusal, the choice, the form), one
     * level at a time, then goes up a folder of the browser; `false` at the list of volumes, so B leaves the screen.
     */
    fun back(): Boolean = when (val open = step) {
        null -> browseDir?.let { browseDir = parentFolder(it, roots) } != null
        is PcStep.Confirm -> true.also { step = closeOnForm(open) }
        is PcStep.NeedsId -> true.also { step = if (open.editing) open.copy(editing = false) else open.form }
        is PcStep.Refused -> true.also { dismissRefusal() }
        is PcStep.Working -> true
        is PcStep.Choose -> true.also { step = null }
    }

    /** What B closes on the form: the title being typed, the container being typed, else the form itself. */
    private fun closeOnForm(open: PcStep.Confirm): PcStep? = when {
        open.typing -> open.copy(typing = false)
        open.editingContainer -> open.copy(editingContainer = false)
        else -> null
    }
}
