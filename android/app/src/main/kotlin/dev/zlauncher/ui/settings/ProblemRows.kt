package dev.zlauncher.ui.settings

import android.content.Context
import androidx.lifecycle.viewModelScope
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.WarningAmber
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ThemeIssue
import dev.zlauncher.nav.AppViewModel
import kotlinx.coroutines.launch

/**
 * The rows that show what the theme validator found (RF-49): the entry to the list of problems of a theme, a pack or
 * the last import, and the list itself, one row per problem with its readable text and where it is.
 */
class ProblemRows(private val app: AppViewModel, private val model: SettingsModel, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** How many problems the installed theme or pack [id] has, as the last reload counted them. */
    fun count(id: String): Int = model.data.themeIssueCounts[id] ?: 0

    /** The row that opens the problems of the theme or pack [id] named [name]; `null` when it has none. */
    fun entryFor(id: String, name: String): SettingRow? {
        val total = count(id)
        if (total == 0) return null
        return SettingRow(
            "problems:$id",
            Icons.Rounded.WarningAmber,
            s(R.string.st_theme_problems, total),
            s(R.string.st_theme_problems_sub),
            Control.Chevron,
            onActivate = { open(name, id) }
        )
    }

    /** The row on the themes list that opens the problems of the last import; `null` when it had none. */
    fun importEntry(): SettingRow? {
        val total = model.problems.imported.size
        if (total == 0) return null
        return SettingRow(
            "import_problems",
            Icons.Rounded.WarningAmber,
            s(R.string.st_import_problems, total),
            s(R.string.st_import_problems_sub),
            Control.Chevron,
            onActivate = {
                model.problems.shown = model.problems.imported
                model.push(Page.ThemeIssues(s(R.string.st_import_problems_title)))
            }
        )
    }

    /** Reads the problems of [id] from the core and opens their page under the title [name]. */
    fun open(name: String, id: String) {
        app.viewModelScope.launch {
            model.problems.shown = app.zl.core.call { it.themeIssues(id) }
            model.push(Page.ThemeIssues(name))
        }
    }

    /** The page: one row per problem, errors before warnings. */
    fun page(): List<SettingRow> {
        val issues = model.problems.shown.sortedBy { !it.isError() }
        if (issues.isEmpty()) return listOf(SettingRow("none", Icons.Rounded.WarningAmber, s(R.string.st_problems_none)))
        return issues.mapIndexed { index, issue -> row(index, issue) }
    }

    /** One problem: its text, then where it is; an error has a different icon from a warning. */
    private fun row(index: Int, issue: ThemeIssue): SettingRow = SettingRow(
        "issue:$index",
        if (issue.isError()) Icons.Rounded.ErrorOutline else Icons.Rounded.WarningAmber,
        s(issueTextRes(issue)),
        issueWhere(issue)
    )
}
