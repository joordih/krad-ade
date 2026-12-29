package dev.getkrad.ui.inbox

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import dev.getkrad.presentation.inbox.InboxState
import dev.getkrad.presentation.inbox.InboxViewModel
import dev.getkrad.presentation.inbox.RequestKind
import dev.getkrad.presentation.inbox.RequestRow
import dev.getkrad.ui.R
import dev.getkrad.ui.components.AgentMark
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.Dot
import dev.getkrad.ui.components.Empty
import dev.getkrad.ui.components.Heading
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.RequestLine
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.components.Touch
import dev.getkrad.ui.components.color
import dev.getkrad.ui.components.focusWidth
import dev.getkrad.ui.components.pressable
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private const val PREVIEW_LINES = 3

@Composable
internal fun InboxView(model: InboxViewModel, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val inbox = state ?: return
    var wanted by rememberSaveable { mutableStateOf<RequestKind?>(null) }
    val kinds = inbox.waiting.map { it.kind }.distinct().sorted()
    val filter = wanted?.takeIf { it in kinds }
    LazyColumn(
        modifier.fillMaxSize(), rememberLazyListState(),
        PaddingValues(Size.large, Size.small, Size.large, Krad.clearance + Size.large),
        verticalArrangement = Arrangement.spacedBy(Size.medium),
    ) {
        if (inbox.waiting.isEmpty()) {
            item(key = "none") {
                Empty(
                    R.drawable.ic_checkmark_circle_02, "All clear",
                    "Permissions, questions and plans from your agents land here.",
                )
            }
        } else {
            item(key = "filter") { Filter(inbox, kinds, filter) { wanted = it } }
        }
        items(inbox.waiting.filter { filter == null || it.kind == filter }, key = { it.key() }) { row ->
            Card(row, inbox.selected == row.route(model.generation()), inbox.link.isQuiet, model)
        }
        if (inbox.history.isNotEmpty()) {
            item(key = "history") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Heading("Earlier", Modifier.weight(1f).padding(start = Size.medium))
                    if (inbox.canClear) Button("Clear", model::clearHistory, tone = Tone.OUTLINE)
                }
            }
            itemsIndexed(inbox.history) { _, row -> RequestLine(row, { model.open(row) }) }
        }
    }
}

@Composable
private fun Filter(
    inbox: InboxState, kinds: List<RequestKind>, chosen: RequestKind?, onChoose: (RequestKind?) -> Unit,
) {
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).selectableGroup()) {
        FilterChip("All", inbox.waiting.size, chosen == null) { onChoose(null) }
        kinds.forEach { kind ->
            FilterChip(kind.label, inbox.waiting.count { it.kind == kind }, chosen == kind) { onChoose(kind) }
        }
    }
}

@Composable
private fun FilterChip(name: String, count: Int, chosen: Boolean, onClick: () -> Unit) {
    val content = if (chosen) Krad.colors.surface else Krad.colors.subtle
    Touch(
        onClick, Modifier.padding(end = Size.tiny).semantics { selected = chosen }, role = Role.Tab,
    ) {
        Row(
            Modifier.heightIn(min = Size.control)
                .background(if (chosen) Krad.colors.strong else Krad.colors.chip, Shape.round)
                .border(Size.hair, Krad.colors.line, Shape.round)
                .padding(horizontal = Size.medium),
            Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
        ) {
            Label(name, style = Type.smallStrong, color = content, lines = 1)
            Label("$count", style = Type.badge, color = content, lines = 1)
        }
    }
}

@Composable
private fun Card(row: RequestRow, chosen: Boolean, live: Boolean, model: InboxViewModel) {
    Column(
        Modifier
            .fillMaxWidth()
            .then(if (chosen) Modifier.border(focusWidth, Krad.colors.strong, Shape.large) else Modifier)
            .pressable(shape = Shape.large, resting = Krad.colors.surface) { model.open(row) }
            .padding(Size.large),
        Arrangement.spacedBy(Size.small),
    ) {
        Row(Modifier, Arrangement.spacedBy(Size.small), Alignment.CenterVertically) {
            Dot(row.kind.color())
            Label(row.kind.label, style = Type.caption, color = Krad.colors.subtle)
            Label(row.at, Modifier.weight(1f), Type.caption, Krad.colors.muted, 1)
            if (row.harness != null) AgentMark(row.harness)
        }
        Label(row.title, style = Type.strong, color = Krad.colors.strong, lines = 2)
        if (row.preview.isNotEmpty()) {
            Label(
                row.preview, Modifier.fillMaxWidth().background(Krad.colors.panel, Shape.small).padding(Size.small),
                Type.code, Krad.colors.subtle, PREVIEW_LINES,
            )
        }
        if (row.place.isNotEmpty()) Label(row.place, style = Type.small, color = Krad.colors.muted, lines = 1)
        Row(horizontalArrangement = Arrangement.spacedBy(Size.small)) {
            val review = when (row.kind) {
                RequestKind.QUESTION -> if (row.ask == null) "Open" else "Answer"
                RequestKind.PLAN, RequestKind.PERMISSION -> if (row.ask == null) "Open" else "Review"
                else -> "Open"
            }
            Button(review, { model.open(row) }, tone = if (row.asks()) Tone.PRIMARY else Tone.QUIET)
            if (row.ask == null && live) Button("Mark seen", { model.dismiss(row) }, tone = Tone.OUTLINE)
        }
    }
}
