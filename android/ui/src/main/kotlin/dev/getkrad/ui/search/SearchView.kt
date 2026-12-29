package dev.getkrad.ui.search

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.ImeAction
import dev.getkrad.domain.search.SearchRuntime
import dev.getkrad.presentation.search.SearchViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Empty
import dev.getkrad.ui.components.Field
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Line
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun SearchView(model: SearchViewModel, besideResults: Boolean, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val query by model.query().observeAsState("")
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Column(modifier.fillMaxSize().padding(horizontal = Size.large)) {
        Field(
            "", query, model::type, "Search", Modifier.fillMaxWidth().focusRequester(focus), singleLine = true,
            options = KeyboardOptions(imeAction = ImeAction.Search),
        )
        Label(
            "Projects, sessions and agents on the connected computer. Messages are not searched.",
            Modifier.padding(vertical = Size.small), Type.small, Krad.colors.muted,
        )
        val shown = state ?: return@Column
        if (shown.searching && shown.hits.isEmpty()) {
            Empty(R.drawable.ic_search_01, "No matches", "Try part of a project, session or agent name.")
        }
        LazyColumn(Modifier.weight(1f)) {
            items(shown.hits) { hit ->
                val (icon, kind) = when (hit.kind) {
                    SearchRuntime.Kind.PROJECT -> R.drawable.ic_folder_01 to "Project"
                    SearchRuntime.Kind.SESSION -> R.drawable.ic_bubble_chat to "Session"
                    SearchRuntime.Kind.AGENT -> R.drawable.ic_flow_connection to "Agent"
                }
                Line(hit.title, hit.detail, kind, { model.open(hit, besideResults) }) {
                    Icon(icon, size = Size.smallIcon)
                }
            }
        }
    }
}
