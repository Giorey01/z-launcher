package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Brush
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.FolderZip
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Upload
import androidx.compose.material.icons.rounded.Title
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.AssetCategory
import dev.zlauncher.core.nativecore.InstalledPack
import dev.zlauncher.core.nativecore.SmartFolderPart
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.theme.ZTheme

/** Rows of the theme pages: the theme page laid out like Cocoon's (theme, parts, imports) and the packs of one layer. */
class ThemeRows(private val app: AppViewModel, private val model: SettingsModel, private val theme: ZTheme, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /**
     * The theme page, in Cocoon's three groups: the theme (applied at once, its settings only on request), then each part
     * of the look on its own pack (icon overlays, the icon, logo and hero of the smart folders, music, sounds), then the
     * ways to bring in more.
     */
    fun themes(): List<SettingRow> = themeGroup() + partGroup() + importGroup()

    /** The theme drop-down (A on an option applies its look) and the row that also takes its settings. */
    private fun themeGroup(): List<SettingRow> {
        val themes = model.data.themes
        val ids = listOf<String?>(null) + themes.map { it.id }
        val names = listOf(s(R.string.st_theme_builtin)) + themes.map { it.name }
        val active = themes.firstOrNull { it.active }
        val pick = Control.Dropdown(names, ids.indexOf(active?.id).coerceAtLeast(0)) { i ->
            model.change(refreshHome = true) { it.applyTheme(ids[i], false) }
        }
        val details = active?.let { detailsOf(it.id, it.author, it.version) } ?: s(R.string.st_theme_pick_sub)
        return listOf(
            SettingRow(
                "theme_pick", Icons.Rounded.Palette, s(R.string.st_theme_pick), details, pick,
                onSecondary = active?.let { problemsAction(it.id, it.name) },
                preview = active?.preview, section = s(R.string.st_theme_section_theme),
            ),
            SettingRow(
                "theme_settings", Icons.Rounded.Brush, s(R.string.st_theme_apply_settings), s(R.string.st_theme_take_settings_sub),
                onActivate = { model.change(refreshHome = true) { it.applyTheme(active?.id, true) } },
            ),
        )
    }

    /** One drop-down per part of the look: follow the theme, or one of the installed packs of that layer. */
    private fun partGroup(): List<SettingRow> {
        val parts = model.data.smartFolderParts
        fun folder(row: PartRow, p: SmartFolderPart) = folderRow(row, p, parts.firstOrNull { it.part == p }?.packId)
        val rows = listOf(
            layerRow(OVERLAYS, AssetCategory.ICON_OVERLAYS),
            folder(FOLDER_ICONS, SmartFolderPart.ICON),
            folder(FOLDER_LOGOS, SmartFolderPart.LOGO),
            folder(FOLDER_HEROES, SmartFolderPart.HERO),
            layerRow(MUSIC, AssetCategory.MUSIC),
            layerRow(SOUNDS, AssetCategory.SOUNDS),
        )
        return rows.mapIndexed { i, r -> if (i == 0) r.copy(section = s(R.string.st_theme_section_parts)) else r }
    }

    /** What a part row shows: its id, icon, title and description. */
    private data class PartRow(val id: String, val icon: ImageVector, val title: Int, val sub: Int)

    /** A drop-down over the packs of [category]: the first option follows the theme. */
    private fun layerRow(row: PartRow, category: AssetCategory): SettingRow {
        val packs = model.data.packs.filter { it.category == category }
        val chosen = packs.firstOrNull { it.explicit }
        return packRow(row, packs, chosen?.id) { id -> model.change(refreshHome = true) { it.setLayerPack(category, id) } }
    }

    /** A drop-down over the smart folder packs for one image of the folders: the first option follows the theme. */
    private fun folderRow(row: PartRow, part: SmartFolderPart, chosen: String?): SettingRow {
        val packs = model.data.packs.filter { it.category == AssetCategory.SMART_FOLDERS }
        return packRow(row, packs, chosen) { id -> model.change(refreshHome = true) { it.setSmartFolderPack(part, id) } }
    }

    /**
     * The row of one part: first the theme's own pack, named like Cocoon names it ("Pixel UI (theme)", or "Follow the
     * theme" when the theme brings none), then the [packs]; Y lists the problems of the chosen pack.
     */
    private fun packRow(row: PartRow, packs: List<InstalledPack>, chosen: String?, set: (String?) -> Unit): SettingRow {
        val ids = listOf<String?>(null) + packs.map { it.id }
        val fromTheme = packs.firstOrNull { it.inUse && !it.explicit }?.let { s(R.string.st_pack_from_theme, it.name) }
        val names = listOf(fromTheme ?: s(R.string.st_pack_follow)) + packs.map { it.name }
        val picked = packs.firstOrNull { it.id == chosen }
        val sub = s(row.sub) + (picked?.let { p -> detailsOf(p.id, p.author, p.version)?.let { "\n$it" } } ?: "")
        return SettingRow(
            "part:${row.id}", row.icon, s(row.title), sub,
            Control.Dropdown(names, ids.indexOf(chosen).coerceAtLeast(0)) { i -> set(ids[i]) },
            onSecondary = picked?.let { problemsAction(it.id, it.name) },
        )
    }

    /** The ways to bring in themes and packs (a Cocoon data folder, its problems list, a ZIP) and to export the one in use. */
    private fun importGroup(): List<SettingRow> {
        val rows = mutableListOf<SettingRow>()
        model.data.cocoon.forEach { dir ->
            val sub = s(R.string.st_theme_import_cocoon_sub, dir.path, dir.themes.toInt(), dir.packs.toInt())
            rows += SettingRow(
                "cocoon:${dir.path}", Icons.Rounded.Download, s(R.string.st_theme_import_cocoon),
                resultOr("cocoon:${dir.path}", sub), onActivate = { importCocoon(dir.path) },
            )
        }
        rows += ProblemRows(app, model, context).importEntry()?.let { listOf(it) }.orEmpty()
        rows += SettingRow(
            "zip", Icons.Rounded.FolderZip, s(R.string.st_theme_import_zip),
            resultOr("zip", s(R.string.st_theme_import_zip_sub)), onActivate = { model.wantZip = true },
        )
        rows += SettingRow(
            "export", Icons.Rounded.Upload, s(R.string.st_theme_export),
            resultOr("export", s(R.string.st_theme_export_sub)), onActivate = { model.wantExport = exportName(theme.name) },
        )
        return rows.mapIndexed { i, r -> if (i == 0) r.copy(section = s(R.string.st_theme_section_import)) else r }
    }

    /** The subtitle of a theme or pack: author and version, and how many validator problems it has (Y lists them). */
    private fun detailsOf(id: String, author: String?, version: String?): String? {
        val problems = ProblemRows(app, model, context).count(id).takeIf { it > 0 }?.let { s(R.string.st_theme_problems_short, it) }
        return listOfNotNull(author, version?.let { "v$it" }, problems).joinToString(" · ").ifEmpty { null }
    }

    /** Y on a theme or pack that has problems opens their list; `null` (nothing) when it has none. */
    private fun problemsAction(id: String, name: String): (() -> Unit)? {
        val rows = ProblemRows(app, model, context)
        return if (rows.count(id) > 0) ({ rows.open(name, id) }) else null
    }

    /** A check mark when the item is the one in use. */
    private fun active(on: Boolean): Control = if (on) Control.Value("✓") else Control.None

    /** The result of the job the row [id] ran last, or [default] while it has none. */
    private fun resultOr(id: String, default: String): String {
        val busyDefault = if (model.busy && model.resultRow == null) s(R.string.st_working) else default
        val message = model.result?.takeIf { model.resultRow == id }
        return message?.let { formatUiMessage(context, it) } ?: busyDefault
    }

    /** Imports the themes and packs of a Cocoon data folder and reports the counts. */
    private fun importCocoon(path: String) {
        model.work("cocoon:$path") {
            val report = app.zl.core.call { it.importFromCocoon(path) }
            model.importMessage(report)
        }
    }

    /** The packs of a layer: follow the theme, or one of the installed packs. */
    fun packs(category: AssetCategory): List<SettingRow> {
        val packs = model.data.packs.filter { it.category == category }
        val rows = mutableListOf<SettingRow>()
        rows += SettingRow(
            "follow",
            Icons.Rounded.Layers,
            s(R.string.st_pack_follow),
            null,
            active(packs.none { it.explicit }),
            onActivate = { model.change { it.setLayerPack(category, null) } }
        )
        packs.forEach { p ->
            val details = detailsOf(p.id, p.author, p.version)
            rows += SettingRow(
                "p:${p.id}",
                Icons.Rounded.Layers,
                p.name,
                details,
                active(p.inUse),
                onSecondary = problemsAction(p.id, p.name),
                onActivate = { model.change { it.setLayerPack(category, p.id) } },
                preview = p.preview
            )
        }
        return rows
    }

    /** The theme in use (kept for callers that style rows by it). */
    val current: ZTheme get() = theme

    private companion object {
        /** The icon overlays row. */
        val OVERLAYS = PartRow("overlays", Icons.Rounded.Layers, R.string.st_part_overlays, R.string.st_part_overlays_sub)

        /** The smart folder icons row. */
        val FOLDER_ICONS = PartRow("folder_icon", Icons.Rounded.Folder, R.string.st_part_folder_icons, R.string.st_part_folder_icons_sub)

        /** The smart folder logos row. */
        val FOLDER_LOGOS = PartRow("folder_logo", Icons.Rounded.Title, R.string.st_part_folder_logos, R.string.st_part_folder_logos_sub)

        /** The smart folder pictures row. */
        val FOLDER_HEROES = PartRow("folder_hero", Icons.Rounded.Image, R.string.st_part_folder_heroes, R.string.st_part_folder_heroes_sub)

        /** The background music row. */
        val MUSIC = PartRow("music", Icons.Rounded.MusicNote, R.string.st_part_music, R.string.st_part_music_sub)

        /** The interface sounds row. */
        val SOUNDS = PartRow("sounds", Icons.AutoMirrored.Rounded.VolumeUp, R.string.st_part_sounds, R.string.st_part_sounds_sub)
    }
}
