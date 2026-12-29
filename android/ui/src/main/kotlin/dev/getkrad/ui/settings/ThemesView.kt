package dev.getkrad.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.getkrad.domain.themes.Palette
import dev.getkrad.presentation.themes.ThemesState
import dev.getkrad.presentation.themes.ThemesViewModel
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.Choice
import dev.getkrad.ui.components.Heading
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Notice
import dev.getkrad.ui.components.Sheet
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type
import dev.getkrad.ui.theme.paint

private val dot = 14.dp

@Composable
internal fun ThemesView(model: ThemesViewModel, onImport: () -> Unit, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val themes = state ?: return
    LazyColumn(
        modifier.fillMaxSize(), rememberLazyListState(), PaddingValues(Size.large),
        verticalArrangement = Arrangement.spacedBy(Size.tiny),
    ) {
        item(key = "actions") {
            Column(verticalArrangement = Arrangement.spacedBy(Size.small)) {
                themes.notice?.let { Notice(it) }
                Button("Import a theme file", onImport, wide = true)
                if (themes.computer.isNotEmpty()) {
                    Button(
                        if (themes.refreshing) "Updating…" else "Update from ${themes.computer}", model::reload,
                        wide = true, enabled = !themes.refreshing,
                    )
                }
                Choice(
                    if (themes.computer.isEmpty()) "Follow the system" else "Follow ${themes.computer}",
                    themes.follows, model::followComputer,
                    detail = "Uses the theme of the computer, or the light or dark one of this device",
                )
            }
        }
        themes.groups.forEach { group ->
            item(key = group.title) { Heading(group.title) }
            items(group.themes, key = { it.key.toString() }) { row ->
                Choice(row.name, row.selected, { model.choose(row.key) }, detail = row.credit, leading = {
                    Swatch(row.palette)
                })
            }
        }
    }
    themes.preview?.let { Preview(it, model) }
}

@Composable
private fun Swatch(palette: Palette) {
    Row(
        Modifier.background(palette.backdrop.paint(), Shape.small)
            .border(Size.hair, Krad.colors.chip, Shape.small).padding(Size.small),
        Arrangement.spacedBy(Size.tiny),
    ) {
        listOf(palette.accent, palette.textStrong, palette.code.keyword, palette.code.string).forEach {
            Box(Modifier.size(dot).background(it.paint(), Shape.round))
        }
    }
}

@Composable
private fun Preview(preview: ThemesState.Preview, model: ThemesViewModel) {
    val palette = preview.palette
    Sheet("Import ${preview.name}", model::dropPreview) {
        Column(Modifier.padding(Size.small), Arrangement.spacedBy(Size.medium)) {
            Column(
                Modifier.fillMaxWidth().background(palette.backdrop.paint(), Shape.medium).padding(Size.large),
                Arrangement.spacedBy(Size.small),
            ) {
                Label("Review the parser", style = Type.title, color = palette.textStrong.paint())
                Label("Claude Code · krad", style = Type.small, color = palette.textMuted.paint())
                Row(
                    Modifier.fillMaxWidth().background(palette.panel.paint(), Shape.small).padding(Size.medium),
                    Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
                ) {
                    Label("return", style = Type.code, color = palette.code.keyword.paint())
                    Label("\"ready\"", style = Type.code, color = palette.code.string.paint())
                    Label("// done", style = Type.code, color = palette.code.comment.paint())
                }
                Swatch(palette)
            }
            if (preview.credit.isNotEmpty()) Label(preview.credit, style = Type.small, color = Krad.colors.muted)
            if (preview.replaces) Notice("You already imported a theme with this id. Importing replaces it.")
            Button(
                if (preview.replaces) "Replace and use" else "Import and use", model::keepPreview,
                wide = true, tone = Tone.PRIMARY,
            )
            Button("Cancel", model::dropPreview, wide = true)
        }
    }
}
