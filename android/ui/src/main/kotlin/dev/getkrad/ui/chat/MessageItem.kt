package dev.getkrad.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontStyle
import dev.getkrad.domain.chat.ChecklistItem
import dev.getkrad.domain.preferences.Toggle
import dev.getkrad.presentation.chat.MessageView
import dev.getkrad.presentation.chat.PartView
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Notice
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.pressable
import dev.getkrad.ui.markdown.MarkdownView
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun MessageItem(message: MessageView, modifier: Modifier = Modifier) {
    if (message.fromUser) {
        Box(modifier.fillMaxWidth().padding(start = Size.huge), Alignment.CenterEnd) {
            SelectionContainer {
                Label(
                    message.text,
                    Modifier.background(Krad.colors.panel, Shape.large).padding(Size.large, Size.medium),
                    color = Krad.colors.strong,
                )
            }
        }
        return
    }
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(Size.medium)) {
        message.parts.runs().forEach { run -> Column { run.forEach { PartItem(it) } } }
        if (message.checklist.isNotEmpty()) Checklist(message.checklist)
        message.error?.let { Notice(it, icon = R.drawable.ic_alert_02) }
        if (message.running) {
            Row(Modifier, Arrangement.spacedBy(Size.small), Alignment.CenterVertically) {
                Spinner()
                Label("Working", style = Type.small, color = Krad.colors.muted)
            }
        }
    }
}

private fun List<PartView>.runs(): List<List<PartView>> =
    fold(mutableListOf<MutableList<PartView>>()) { runs, part ->
        val last = runs.lastOrNull()
        val apart = last == null || part is PartView.Text || last.last() is PartView.Text
        if (apart) runs += mutableListOf(part) else last += part
        runs
    }

@Composable
private fun PartItem(part: PartView) {
    when (part) {
        is PartView.Text -> SelectionContainer { MarkdownView(part.blocks) }
        is PartView.Thinking -> Foldable("Thinking", "", R.drawable.ic_idea_01, null) {
            Label(part.text, style = Type.small.copy(fontStyle = FontStyle.Italic), color = Krad.colors.muted)
        }
        is PartView.Tool -> ToolItem(part)
        is PartView.Decision -> Label(
            "${part.subject} · ${part.verdict}", style = Type.small, color = Krad.colors.muted,
        )
    }
}

@Composable
private fun ToolItem(tool: PartView.Tool) {
    val icon = when (tool.state) {
        PartView.Tool.State.FAILED -> R.drawable.ic_alert_02
        else -> R.drawable.ic_command_line
    }
    Foldable(tool.verb, tool.target, icon, tool.state, tool.hasDetail()) {
        tool.edits.forEach { DiffView(it) }
        if (tool.output.isNotEmpty()) {
            SelectionContainer { Label(tool.output, style = Type.code, color = Krad.colors.subtle) }
        }
    }
}

@Composable
private fun Foldable(
    name: String,
    detail: String,
    icon: Int,
    state: PartView.Tool.State?,
    opens: Boolean = true,
    content: @Composable () -> Unit,
) {
    val starts = Krad.preferences.has(Toggle.TOOL_DETAILS) && state != null
    var open by remember(starts) { mutableStateOf(starts && opens) }
    val failed = state == PartView.Tool.State.FAILED
    Column(Modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = Size.touch)
                .pressable(opens, Shape.small) { open = !open }
                .semantics {
                    stateDescription = listOfNotNull(
                        state?.label, if (!opens) null else if (open) "Expanded" else "Collapsed",
                    ).joinToString(", ")
                }
                .padding(horizontal = Size.small),
            Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
        ) {
            if (state == PartView.Tool.State.RUNNING) Spinner() else Icon(
                icon, tint = if (failed) Krad.colors.error else Krad.colors.muted, size = Size.smallIcon,
            )
            Label(name, style = Type.smallStrong, color = if (failed) Krad.colors.error else Krad.colors.subtle)
            Label(detail, Modifier.weight(1f), Type.code, Krad.colors.muted, 1)
            if (opens) {
                Icon(
                    if (open) R.drawable.ic_arrow_down_01 else R.drawable.ic_arrow_right_01,
                    tint = Krad.colors.muted, size = Size.smallIcon,
                )
            }
        }
        if (open) {
            Column(
                Modifier.fillMaxWidth().background(Krad.colors.surface, Shape.medium).padding(Size.medium),
                Arrangement.spacedBy(Size.small),
            ) { content() }
        }
    }
}

@Composable
private fun Checklist(items: List<ChecklistItem>) {
    Column(
        Modifier.fillMaxWidth().background(Krad.colors.surface, Shape.medium).padding(Size.medium),
        Arrangement.spacedBy(Size.small),
    ) {
        items.forEach { item ->
            val (icon, state) = when (item.status) {
                ChecklistItem.Status.DONE -> R.drawable.ic_checkmark_circle_02 to "Done"
                ChecklistItem.Status.ACTIVE -> R.drawable.ic_arrow_right_01 to "In progress"
                ChecklistItem.Status.PENDING -> R.drawable.ic_list_view to "Pending"
            }
            Row(Modifier.semantics(true) { stateDescription = state }, Arrangement.spacedBy(Size.small)) {
                Icon(
                    icon,
                    tint = if (item.status == ChecklistItem.Status.DONE) Krad.colors.success else Krad.colors.muted,
                    size = Size.smallIcon,
                )
                Label(item.text, style = Type.small)
            }
        }
    }
}
