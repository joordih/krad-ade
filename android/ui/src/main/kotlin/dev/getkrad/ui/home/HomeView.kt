package dev.getkrad.ui.home

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.getkrad.domain.preferences.Toggle
import dev.getkrad.presentation.arcade.ArcadeViewModel
import dev.getkrad.presentation.chat.NewChatViewModel
import dev.getkrad.presentation.chat.Suggestion
import dev.getkrad.presentation.home.HomeState
import dev.getkrad.presentation.home.HomeViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.arcade.ArcadeView
import dev.getkrad.ui.chat.StartComposer
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.ChatLine
import dev.getkrad.ui.components.Group
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.RequestLine
import dev.getkrad.ui.components.SettingRow
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.components.Touch
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val sideBySide = 900.dp
private const val LISTED = 4

@Composable
internal fun HomeView(
    model: HomeViewModel, starting: NewChatViewModel, arcade: ArcadeViewModel, modifier: Modifier = Modifier,
) {
    val state by model.state().observeAsState()
    val home = state ?: return
    BoxWithConstraints(modifier.fillMaxSize()) {
        if (maxWidth >= sideBySide) {
            Row(Modifier.fillMaxSize()) {
                Pane(Modifier.weight(1f)) { Start(starting, arcade) }
                Pane(Modifier.weight(1f)) {
                    Activity(home, model, detailed = true)
                    Recent(home, model)
                }
            }
        } else {
            Pane(Modifier.fillMaxSize()) {
                Start(starting, arcade)
                Activity(home, model, detailed = false)
                Recent(home, model)
            }
        }
    }
}

@Composable
private fun Pane(modifier: Modifier, content: @Composable ColumnScope.() -> Unit) {
    Box(modifier.fillMaxHeight().verticalScroll(rememberScrollState()), Alignment.TopCenter) {
        Column(
            Modifier.widthIn(max = Size.home).fillMaxWidth()
                .padding(start = Size.large, end = Size.large, top = Size.small, bottom = Krad.clearance + Size.large),
            Arrangement.spacedBy(Size.large), content = content,
        )
    }
}

@Composable
private fun Start(starting: NewChatViewModel, arcade: ArcadeViewModel) {
    if (Krad.preferences.has(Toggle.ARCADE)) {
        ArcadeView(arcade)
    } else {
        Label(
            "What should we work on?", Modifier.padding(vertical = Size.wide), Type.display, Krad.colors.strong,
        )
    }
    StartComposer(starting)
    if (Krad.preferences.has(Toggle.SUGGESTIONS)) Suggestions(starting)
}

@Composable
private fun Activity(home: HomeState, model: HomeViewModel, detailed: Boolean) {
    Group("Activity") {
        if (home.waiting.isNotEmpty()) {
            SettingRow(
                "Waiting for you", R.drawable.ic_notification_01, home.waiting.first().title,
                "${home.waiting.size}", onClick = model::openInbox,
            )
            if (detailed) home.waiting.take(LISTED).forEach { RequestLine(it, { model.open(it) }) }
        }
        SettingRow(
            if (home.working.isEmpty()) "No agents working" else "Working", R.drawable.ic_layers_01,
            home.working.firstOrNull()?.title.orEmpty(), if (home.working.isEmpty()) "" else "${home.working.size}",
            onClick = model::openSessions,
        )
        if (detailed) home.working.take(LISTED).forEach { ChatLine(it, { model.open(it.chat) }) }
        SettingRow(
            "Usage", R.drawable.ic_target_02, home.capacity?.source ?: "No limits yet",
            home.capacity?.let { "${it.left}% left" }.orEmpty(), onClick = model::openUsage,
        )
    }
}

@Composable
private fun Loading() {
    Box(Modifier.fillMaxWidth().padding(Size.wide), Alignment.Center) { Spinner(size = Size.icon) }
}

@Composable
private fun Suggestions(model: NewChatViewModel) {
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), Arrangement.spacedBy(Size.small)) {
        Suggestion.entries.forEach { Button(it.label, { model.suggest(it) }, tone = Tone.OUTLINE) }
    }
}

@Composable
private fun Recent(home: HomeState, model: HomeViewModel) {
    if (home.recent.isEmpty()) {
        if (home.link.isBusy) Loading()
        return
    }
    Column {
        Row(Modifier.padding(start = Size.medium), verticalAlignment = Alignment.CenterVertically) {
            Label(
                "Recent", Modifier.weight(1f).semantics { heading() }, Type.caption, Krad.colors.muted,
            )
            if (home.hasMore()) {
                Touch(model::openSessions) {
                    Label("All sessions", Modifier.padding(horizontal = Size.medium), Type.caption, Krad.colors.subtle)
                }
            }
        }
        home.recent.forEach { ChatLine(it, { model.open(it.chat) }) }
    }
}
