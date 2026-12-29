package dev.getkrad.ui.sessions

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import dev.getkrad.presentation.sessions.ChatRow
import dev.getkrad.presentation.sessions.ProjectGroup
import dev.getkrad.presentation.sessions.SessionsViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.ChatLine
import dev.getkrad.ui.components.Empty
import dev.getkrad.ui.components.Field
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.IconButton
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.ProjectBadge
import dev.getkrad.ui.components.Sheet
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.SwitchRow
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.components.pressable
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun SessionsView(model: SessionsViewModel, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val sessions = state ?: return
    var folded by rememberSaveable { mutableStateOf(emptyList<String>()) }
    var editing by remember { mutableStateOf<ChatRow?>(null) }
    if (sessions.groups.isEmpty()) {
        Nothing(sessions.link.isBusy, modifier)
        return
    }
    LazyColumn(
        modifier.fillMaxSize(), rememberLazyListState(),
        PaddingValues(Size.small, Size.small, Size.small, Krad.clearance + Size.large),
    ) {
        sessions.groups.forEach { group ->
            val open = group.key() !in folded
            item(key = "group/${group.key()}") {
                Shelf(group, open, { folded = if (open) folded + group.key() else folded - group.key() }) {
                    if (sessions.canStart && group.project != null) {
                        IconButton(
                            R.drawable.ic_add_01, "New chat in ${group.name}",
                            { model.start(group.environment, group.project) }, tone = Tone.QUIET,
                        )
                    }
                }
            }
            if (open) {
                items(group.chats, key = { "chat/${it.chat.environment}/${it.chat.terminal}" }) { row ->
                    ChatLine(
                        row, { model.open(row.chat) }, selected = row.chat == sessions.selected, showsProject = false,
                        onHold = if (sessions.canStart && !row.nested) ({ editing = row }) else null,
                    )
                }
            }
        }
    }
    editing?.let { Editor(it, model) { editing = null } }
}

@Composable
private fun Nothing(busy: Boolean, modifier: Modifier) {
    Box(modifier.fillMaxSize(), Alignment.Center) {
        if (busy) {
            Spinner(size = Size.wide)
        } else {
            Empty(
                R.drawable.ic_layers_01, "No sessions yet",
                "Sessions you start here or on your computer show up in this list.",
            )
        }
    }
}

@Composable
private fun Shelf(group: ProjectGroup, open: Boolean, onFold: () -> Unit, action: @Composable () -> Unit) {
    Row(Modifier.padding(top = Size.small, end = Size.small), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier
                .weight(1f)
                .heightIn(min = Size.touch)
                .pressable(onClick = onFold)
                .semantics {
                    heading()
                    stateDescription = if (open) "Expanded" else "Collapsed"
                }
                .padding(horizontal = Size.medium),
            Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
        ) {
            ProjectBadge(group.name)
            Label(group.name, Modifier.weight(1f, fill = false), Type.strong, Krad.colors.strong, 1)
            if (group.place.isNotEmpty()) Label(group.place, style = Type.small, color = Krad.colors.muted, lines = 1)
            if (!open) Label("${group.chats.size}", style = Type.small, color = Krad.colors.muted)
            Icon(
                if (open) R.drawable.ic_arrow_down_01 else R.drawable.ic_arrow_right_01, tint = Krad.colors.muted,
                size = Size.smallIcon,
            )
        }
        action()
    }
}

@Composable
private fun Editor(row: ChatRow, model: SessionsViewModel, onClose: () -> Unit) {
    var name by remember(row) { mutableStateOf(row.title) }
    Sheet("Session options", onClose) {
        Column(Modifier.padding(Size.small), Arrangement.spacedBy(Size.medium)) {
            Field("Name", name, { name = it }, "Session name", singleLine = true)
            SwitchRow(
                "Mute", row.muted, {
                    model.toggleMute(row)
                    onClose()
                },
                R.drawable.ic_notification_off_01, "It stops raising notices when it finishes or needs you",
            )
            Button(
                "Save name", {
                    model.rename(row, name)
                    onClose()
                },
                tone = Tone.PRIMARY, enabled = name.isNotBlank(), wide = true,
            )
        }
    }
}
