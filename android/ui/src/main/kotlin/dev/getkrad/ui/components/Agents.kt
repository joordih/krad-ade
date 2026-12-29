package dev.getkrad.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.getkrad.domain.agents.Harness
import dev.getkrad.presentation.inbox.RequestKind
import dev.getkrad.presentation.inbox.RequestRow
import dev.getkrad.presentation.sessions.ChatRow
import dev.getkrad.presentation.sessions.Status
import dev.getkrad.ui.R
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val projectWidth = 120.dp
private val badge = 20.dp

@Composable
internal fun AgentMark(harness: Harness?, modifier: Modifier = Modifier, size: Dp = Size.smallIcon) {
    val id = harness?.id.orEmpty().lowercase()
    val icon = when {
        "claude" in id -> R.drawable.ic_brand_claude
        "codex" in id -> R.drawable.ic_brand_openai
        "opencode" in id -> R.drawable.ic_brand_opencode
        "antigravity" in id -> R.drawable.ic_brand_antigravity
        "command" in id -> R.drawable.ic_brand_command_code
        else -> R.drawable.ic_bubble_chat
    }
    Icon(icon, modifier, size = size)
}

@Composable
internal fun ProjectBadge(name: String, modifier: Modifier = Modifier) {
    Box(
        modifier.size(badge).background(Krad.colors.strong, Shape.badge).clearAndSetSemantics { },
        Alignment.Center,
    ) {
        Label(name.take(1).uppercase(), style = Type.badge, color = Krad.colors.surface)
    }
}

@Composable
internal fun Dot(color: Color, modifier: Modifier = Modifier) {
    Box(modifier.size(Size.dot).background(color, Shape.round))
}

@Composable
private fun StatusMark(status: Status) {
    when (status) {
        Status.WORKING -> Spinner(size = Size.medium)
        Status.NEEDS_YOU -> Dot(Krad.colors.attention)
        Status.FAILED -> Dot(Krad.colors.error)
        Status.FINISHED -> Dot(Krad.colors.success)
        Status.IDLE -> Unit
    }
}

@Composable
internal fun ChatLine(
    row: ChatRow,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    showsProject: Boolean = true,
    onHold: (() -> Unit)? = null,
) {
    Row(
        modifier
            .fillMaxWidth()
            .padding(start = if (row.nested) Size.wide else 0.dp)
            .heightIn(min = Size.touch)
            .pressable(
                resting = if (selected) Krad.colors.selected else Color.Transparent, onClick = onOpen,
                onHold = onHold, holdLabel = if (onHold == null) null else "Session options",
            )
            .semantics {
                this.selected = selected
                stateDescription = row.status.label
            }
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        AgentMark(row.harness, size = Size.mark)
        Label(row.title, Modifier.weight(1f), Type.body, Krad.colors.strong, 1)
        if (row.muted) {
            Icon(
                R.drawable.ic_notification_off_01, tint = Krad.colors.muted, size = Size.smallIcon,
                description = "Muted",
            )
        }
        if (showsProject && row.project.isNotEmpty()) {
            Label(row.project, Modifier.widthIn(max = projectWidth), Type.small, Krad.colors.muted, 1)
        }
        Box(Modifier.size(Size.medium), Alignment.Center) { StatusMark(row.status) }
    }
}

@Composable
internal fun RequestKind.color(): Color = when (this) {
    RequestKind.ERROR -> Krad.colors.error
    RequestKind.FINISHED -> Krad.colors.success
    else -> Krad.colors.attention
}

@Composable
internal fun RequestLine(
    row: RequestRow,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
) {
    val detail = listOf(row.kind.label, row.place, row.at).filter { it.isNotEmpty() }.joinToString(" · ")
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .pressable(resting = if (selected) Krad.colors.selected else Color.Transparent, onClick = onOpen)
            .semantics { this.selected = selected }
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        Dot(row.kind.color())
        Column(Modifier.weight(1f)) {
            Label(row.title, style = Type.body, color = Krad.colors.strong, lines = 1)
            Label(detail, style = Type.small, color = Krad.colors.muted, lines = 1)
        }
        Icon(R.drawable.ic_arrow_right_01, tint = Krad.colors.muted, size = Size.smallIcon)
    }
}

@Composable
internal fun Line(title: String, detail: String, kind: String, onOpen: () -> Unit, mark: @Composable () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .pressable(onClick = onOpen)
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        mark()
        Column(Modifier.weight(1f)) {
            Label(title, style = Type.body, color = Krad.colors.strong, lines = 2)
            if (detail.isNotEmpty()) Label(detail, style = Type.small, color = Krad.colors.muted, lines = 1)
        }
        Label(kind, style = Type.small, color = Krad.colors.muted, lines = 1)
    }
}
