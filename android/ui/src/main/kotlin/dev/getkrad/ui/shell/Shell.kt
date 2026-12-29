package dev.getkrad.ui.shell

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.unit.dp
import dev.getkrad.presentation.navigation.Route
import dev.getkrad.presentation.navigation.Section
import dev.getkrad.presentation.navigation.Tool
import dev.getkrad.presentation.shell.ShellState
import dev.getkrad.ui.R
import dev.getkrad.ui.chat.ChatScreenView
import dev.getkrad.ui.chat.NewChatView
import dev.getkrad.ui.components.Empty
import dev.getkrad.ui.components.Notice
import dev.getkrad.ui.home.HomeView
import dev.getkrad.ui.inbox.InboxView
import dev.getkrad.ui.inbox.RequestView
import dev.getkrad.ui.pairing.PairingView
import dev.getkrad.ui.search.SearchView
import dev.getkrad.ui.sessions.SessionsView
import dev.getkrad.ui.settings.SettingsView
import dev.getkrad.ui.settings.ThemesView
import dev.getkrad.ui.theme.Clearance
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.usage.UsageView

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun Shell(models: KradModels, host: KradHost) {
    val state by models.shell.state().observeAsState()
    val shell = state ?: return
    BackHandler(shell.paired && shell.place.canGoBack()) { models.shell.back() }
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(listOf(Krad.colors.backdrop, Krad.colors.backdropEnd)))
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        when {
            !shell.paired -> PairingView(models.pairing, host::scanCode)
            maxWidth >= Size.twoPanes -> TwoPanes(shell, models, host)
            else -> OnePane(shell, models, host, showsDock = !WindowInsets.isImeVisible)
        }
    }
}

@Composable
private fun OnePane(shell: ShellState, models: KradModels, host: KradHost, showsDock: Boolean) {
    val place = shell.place
    val tool = place.tool().orElse(null)
    val route = place.route().orElse(null)
    val kept = rememberSaveableStateHolder()
    val root = tool == null && route == null
    val live = shell.live?.takeUnless { place.section == Section.HOME || it.asks && place.section == Section.INBOX }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize()) {
            if (root) SectionHeader(shell, models, wide = false) else RouteHeader(shell, models, wide = false)
            Notices(shell, models)
            Box(Modifier.weight(1f)) {
                when {
                    tool != null -> ToolView(tool, models, host, beside = false)
                    route != null -> RouteView(route, models)
                    else -> kept.SaveableStateProvider(place.section.name) {
                        Clearance(if (showsDock) dockHeight(live != null) else 0.dp) {
                            SectionView(place.section, models)
                        }
                    }
                }
            }
        }
        if (root && showsDock) Dock(shell, live, models, Modifier.align(Alignment.BottomCenter))
    }
}

@Composable
private fun TwoPanes(shell: ShellState, models: KradModels, host: KradHost) {
    val place = shell.place
    val tool = place.tool().orElse(null)
    val route = place.route().orElse(null)
    val listed = place.section == Section.SESSIONS || place.section == Section.INBOX
    Row(Modifier.fillMaxSize()) {
        Rail(shell, models, Modifier.width(Size.rail).fillMaxHeight())
        Column(Modifier.weight(1f)) {
            Notices(shell, models)
            when {
                tool != null && tool != Tool.SEARCH -> {
                    RouteHeader(shell, models, wide = true)
                    ToolView(tool, models, host, beside = false)
                }
                tool == null && route == null && !listed -> {
                    SectionHeader(shell, models, wide = true)
                    SectionView(place.section, models)
                }
                else -> Beside(shell, models, host)
            }
        }
    }
}

@Composable
private fun Beside(shell: ShellState, models: KradModels, host: KradHost) {
    val kept = rememberSaveableStateHolder()
    val place = shell.place
    val route = place.route().orElse(null)
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.width(Size.listPane).fillMaxHeight()) {
            if (place.tool().isPresent) {
                RouteHeader(shell, models, wide = true)
                ToolView(Tool.SEARCH, models, host, beside = true)
            } else {
                val list = if (place.section == Section.INBOX) Section.INBOX else Section.SESSIONS
                SectionHeader(shell, models, wide = true)
                kept.SaveableStateProvider(list.name) { SectionView(list, models) }
            }
        }
        Box(Modifier.width(Size.hair).fillMaxHeight().background(Krad.colors.chip))
        Column(Modifier.weight(1f).fillMaxHeight()) {
            if (route != null) {
                if (place.tool().isEmpty) RouteHeader(shell, models, wide = true)
                RouteView(route, models)
            } else {
                Box(Modifier.fillMaxSize(), Alignment.Center) {
                    Empty(
                        R.drawable.ic_layers_01, "Nothing selected", "Choose something on the left to open it here.",
                    )
                }
            }
        }
    }
}

@Composable
private fun Notices(shell: ShellState, models: KradModels) {
    if (!shell.link.isQuiet) LinkBanner(shell.link, models)
    shell.problem?.let {
        Notice(it, Modifier.padding(Size.large, Size.tiny), R.drawable.ic_alert_02, models.shell::dismissProblem)
    }
}

@Composable
private fun SectionView(section: Section, models: KradModels) {
    when (section) {
        Section.HOME -> HomeView(models.home, models.newChat, models.arcade)
        Section.SESSIONS -> SessionsView(models.sessions)
        Section.INBOX -> InboxView(models.inbox)
    }
}

@Composable
private fun RouteView(route: Route, models: KradModels) {
    when (route) {
        is Route.Chat -> ChatScreenView(models.chat)
        is Route.Request -> RequestView(models.request)
        is Route.NewChat -> NewChatView(models.newChat)
    }
}

@Composable
private fun ToolView(tool: Tool, models: KradModels, host: KradHost, beside: Boolean) {
    when (tool) {
        Tool.SEARCH -> SearchView(models.search, beside)
        Tool.SETTINGS -> SettingsView(models.settings)
        Tool.THEMES -> ThemesView(models.themes, host::pickTheme)
        Tool.PAIRING -> PairingView(models.pairing, host::scanCode)
        Tool.USAGE -> UsageView(models.usage)
    }
}
