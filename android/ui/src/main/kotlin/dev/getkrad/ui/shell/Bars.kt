package dev.getkrad.ui.shell

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.getkrad.presentation.navigation.Route
import dev.getkrad.presentation.navigation.Section
import dev.getkrad.presentation.navigation.Tool
import dev.getkrad.presentation.shell.LinkView
import dev.getkrad.presentation.shell.ShellState
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.Dot
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.IconButton
import dev.getkrad.ui.components.KradMark
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Menu
import dev.getkrad.ui.components.MenuItem
import dev.getkrad.ui.components.MenuTitle
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.components.Touch
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val computerWidth = 150.dp

@Composable
internal fun RouteHeader(shell: ShellState, models: KradModels, wide: Boolean) {
    val tool = shell.place.tool().orElse(null)
    val route = shell.place.route().orElse(null)
    val chat by models.chat.state().observeAsState()
    val open = chat?.takeIf { tool == null && route is Route.Chat && it.isOpen }
    val title = when (tool) {
        Tool.SEARCH -> "Search"
        Tool.SETTINGS -> "Settings"
        Tool.THEMES -> "Themes"
        Tool.PAIRING -> "Pair a computer"
        Tool.USAGE -> "Usage"
        null -> when (route) {
            is Route.Request -> "Request"
            is Route.NewChat -> "New chat"
            else -> open?.title.orEmpty()
        }
    }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Size.small, vertical = Size.tiny),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(R.drawable.ic_arrow_left_01, "Back", models.shell::back, tone = Tone.QUIET)
        Column(Modifier.weight(1f).padding(horizontal = Size.small)) {
            Label(title, Modifier.semantics { heading() }, Type.title, Krad.colors.strong, 1)
            if (open != null) Label(open.place, style = Type.small, color = Krad.colors.muted, lines = 1)
        }
        if (tool == null && !wide) {
            IconButton(R.drawable.ic_search_01, "Search", { models.shell.use(Tool.SEARCH) }, tone = Tone.QUIET)
        }
    }
}

@Composable
internal fun SectionHeader(shell: ShellState, models: KradModels, wide: Boolean) {
    val home = shell.place.section == Section.HOME
    Row(
        Modifier.fillMaxWidth().padding(start = Size.large, end = Size.small, top = Size.small, bottom = Size.tiny),
        Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
    ) {
        if (home && !wide) KradMark()
        Label(
            if (home && !wide) "Krad" else shell.place.section.label, Modifier.weight(1f).semantics { heading() },
            Type.display, Krad.colors.strong, 1,
        )
        ComputerMenu(shell, models)
        if (!wide) {
            IconButton(
                R.drawable.ic_settings_02, "Settings", { models.shell.use(Tool.SETTINGS) }, tone = Tone.QUIET,
            )
        }
    }
}

@Composable
private fun ComputerMenu(shell: ShellState, models: KradModels) {
    val settings by models.settings.state().observeAsState()
    val dot = when {
        shell.link.isQuiet -> Krad.colors.success
        shell.link.isBusy -> Krad.colors.attention
        else -> Krad.colors.error
    }
    Menu({ open ->
        val description = "Computer ${shell.computer}, ${shell.link.title}"
        Touch(open, Modifier.semantics(true) { contentDescription = description }) {
            Row(
                Modifier.widthIn(max = computerWidth).heightIn(min = Size.control)
                    .background(Krad.colors.chip, Shape.round)
                    .border(Size.hair, Krad.colors.line, Shape.round).padding(horizontal = Size.medium),
                Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
            ) {
                Dot(dot)
                Label(
                    shell.computer.ifEmpty { "Computers" }, Modifier.weight(1f, fill = false), Type.smallStrong,
                    Krad.colors.strong, 1,
                )
            }
        }
    }) { close ->
        MenuTitle(shell.link.title)
        settings?.computers?.forEach { computer ->
            MenuItem(computer.name, chosen = computer.id() == settings?.active, onClick = {
                close()
                if (computer.id() != settings?.active) models.settings.use(computer)
            })
        }
        MenuItem("Reconnect", leading = { Icon(R.drawable.ic_refresh) }, onClick = {
            close()
            models.shell.retry()
        })
        MenuItem("Pair another computer", leading = { Icon(R.drawable.ic_add_01) }, onClick = {
            close()
            models.shell.use(Tool.PAIRING)
        })
    }
}

@Composable
internal fun LinkBanner(link: LinkView, models: KradModels) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(Size.large, Size.tiny)
            .background(Krad.colors.surface, Shape.large)
            .padding(horizontal = Size.large)
            .heightIn(min = Size.touch)
            .semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        if (link.isBusy) {
            Spinner()
        } else {
            Icon(R.drawable.ic_plug_socket, tint = Krad.colors.attention, size = Size.smallIcon)
        }
        Column(Modifier.weight(1f).padding(vertical = Size.small)) {
            Label(link.title, style = Type.smallStrong, color = Krad.colors.strong)
            if (link.detail.isNotEmpty()) Label(link.detail, style = Type.small, color = Krad.colors.muted)
        }
        if (link.canRetry()) Button("Retry", models.shell::retry)
        if (link.canPair()) Button("Pair", { models.shell.use(Tool.PAIRING) }, tone = Tone.PRIMARY)
    }
}
