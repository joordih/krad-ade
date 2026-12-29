package dev.getkrad.ui.shell

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.getkrad.presentation.navigation.Section
import dev.getkrad.presentation.navigation.Tool
import dev.getkrad.presentation.shell.LiveChat
import dev.getkrad.presentation.shell.ShellState
import dev.getkrad.ui.R
import dev.getkrad.ui.components.AgentMark
import dev.getkrad.ui.components.Dot
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.pressable
import dev.getkrad.ui.components.rememberTap
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private const val LARGEST_LABELLED = 1.35f
private val barHeight = 60.dp
private val liveHeight = 52.dp
private val inset = 4.dp
private val lift = 5.dp
private val widest = 460.dp

internal fun dockHeight(live: Boolean) = barHeight + Size.wide + if (live) liveHeight + Size.small else 0.dp

@DrawableRes
internal fun Section.icon() = when (this) {
    Section.HOME -> R.drawable.ic_home_01
    Section.SESSIONS -> R.drawable.ic_layers_01
    Section.INBOX -> R.drawable.ic_notification_01
}

internal fun Section.described(waiting: Int) =
    if (this == Section.INBOX && waiting > 0) "$label, $waiting waiting" else label

@Composable
internal fun Modifier.glass(): Modifier = shadow(lift, Shape.round)
    .background(Krad.colors.surface, Shape.round)
    .border(Size.hair, Krad.colors.line, Shape.round)

@Composable
internal fun Dock(shell: ShellState, live: LiveChat?, models: KradModels, modifier: Modifier = Modifier) {
    val end = Krad.colors.backdropEnd
    Column(
        modifier
            .fillMaxWidth()
            .background(Brush.verticalGradient(listOf(end.copy(alpha = 0f), end)))
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.small), Alignment.CenterHorizontally,
    ) {
        live?.let { LiveBar(it, { models.shell.open(it) }, Modifier.widthIn(max = widest)) }
        Row(Modifier.widthIn(max = widest), Arrangement.spacedBy(Size.small)) {
            Tabs(shell, models.shell::go, Modifier.weight(1f))
            Box(
                Modifier
                    .size(barHeight)
                    .glass()
                    .pressable(shape = Shape.round) { models.shell.use(Tool.SEARCH) }
                    .semantics { contentDescription = "Search" },
                Alignment.Center,
            ) { Icon(R.drawable.ic_search_01, tint = Krad.colors.strong) }
        }
    }
}

@Composable
private fun Tabs(shell: ShellState, onGo: (Section) -> Unit, modifier: Modifier) {
    BoxWithConstraints(modifier.height(barHeight).glass().padding(inset)) {
        val width = maxWidth / Section.entries.size
        val start by animateDpAsState(width * shell.place.section.ordinal, spring(), label = "tab")
        Box(Modifier.offset(x = start).size(width, maxHeight).background(Krad.colors.chip, Shape.round))
        Row(Modifier.selectableGroup()) {
            val size = Modifier.width(width).height(this@BoxWithConstraints.maxHeight)
            Section.entries.forEach { Tab(it, shell, onGo, size) }
        }
    }
}

@Composable
private fun Tab(section: Section, shell: ShellState, onGo: (Section) -> Unit, modifier: Modifier) {
    val selected = shell.place.section == section
    val color = if (selected) Krad.colors.strong else Krad.colors.muted
    val waiting = if (section == Section.INBOX) shell.waiting else 0
    val tap = rememberTap()
    Column(
        modifier
            .clip(Shape.round)
            .selectable(selected, role = Role.Tab) {
                tap()
                onGo(section)
            }
            .semantics(true) { contentDescription = section.described(waiting) },
        Arrangement.Center, Alignment.CenterHorizontally,
    ) {
        Box {
            Icon(section.icon(), tint = color, size = Size.mark)
            if (waiting > 0) Badge(waiting, Modifier.align(Alignment.TopEnd).offset(Size.medium, -Size.tiny))
        }
        if (LocalDensity.current.fontScale <= LARGEST_LABELLED) {
            Label(section.label, style = Type.badge, color = color, lines = 1)
        }
    }
}

@Composable
internal fun Badge(count: Int, modifier: Modifier = Modifier) {
    Box(
        modifier.heightIn(min = Size.large).widthIn(min = Size.large).background(Krad.colors.attention, Shape.round)
            .padding(horizontal = Size.tiny),
        Alignment.Center,
    ) { Label("$count", style = Type.badge, color = Krad.colors.surface, lines = 1) }
}

@Composable
internal fun LiveBar(live: LiveChat, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = liveHeight)
            .glass()
            .pressable(
                shape = Shape.round, resting = Color.Transparent,
                label = if (live.asks) "Answer" else "Open chat", onClick = onOpen,
            )
            .padding(horizontal = Size.large, vertical = Size.tiny),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        if (live.asks) Dot(Krad.colors.attention) else Spinner(size = Size.medium)
        Column(Modifier.weight(1f)) {
            Label(live.title, style = Type.smallStrong, color = Krad.colors.strong, lines = 1)
            if (live.detail.isNotEmpty()) {
                Label(live.detail, style = Type.caption, color = Krad.colors.muted, lines = 1)
            }
        }
        AgentMark(live.harness, size = Size.icon)
    }
}
