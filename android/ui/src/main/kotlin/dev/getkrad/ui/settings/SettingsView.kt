package dev.getkrad.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import dev.getkrad.domain.agents.PermissionMode
import dev.getkrad.domain.arcade.ArcadeGame
import dev.getkrad.domain.preferences.TextSize
import dev.getkrad.domain.preferences.Toggle
import dev.getkrad.presentation.settings.SettingsState
import dev.getkrad.presentation.settings.SettingsViewModel
import dev.getkrad.presentation.settings.ThemeMode
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Group
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Menu
import dev.getkrad.ui.components.MenuItem
import dev.getkrad.ui.components.Notice
import dev.getkrad.ui.components.Segments
import dev.getkrad.ui.components.SettingRow
import dev.getkrad.ui.components.SwitchRow
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private const val COMPUTER_MODE = "Same as the computer"

@Composable
internal fun SettingsView(model: SettingsViewModel, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val settings = state ?: return
    Box(modifier.fillMaxSize().verticalScroll(rememberScrollState()), Alignment.TopCenter) {
        Column(
            Modifier.widthIn(max = Size.home).fillMaxWidth().padding(Size.large),
            Arrangement.spacedBy(Size.wide),
        ) {
            settings.notice?.let { Notice(it) }
            Appearance(settings, model)
            Home(settings, model)
            Chats(settings, model)
            Privacy(settings, model)
            Computers(settings, model)
            About(settings)
        }
    }
}

@Composable
private fun Toggled(
    toggle: Toggle, title: String, icon: Int, settings: SettingsState, model: SettingsViewModel, detail: String = "",
    enabled: Boolean = true,
) {
    SwitchRow(title, settings.preferences.has(toggle), { model.set(toggle, it) }, icon, detail, enabled)
}

@Composable
private fun Appearance(settings: SettingsState, model: SettingsViewModel) {
    Group("Appearance") {
        Segments(
            listOf(ThemeMode.SYSTEM, ThemeMode.LIGHT, ThemeMode.DARK), settings.themeMode, { it.label }, model::paint,
            Modifier.padding(Size.small),
        )
        SettingRow(
            "Theme", R.drawable.ic_sun_03, value = settings.theme.ifEmpty { "Automatic" }, onClick = model::openThemes,
        )
        Toggled(
            Toggle.COMPUTER_THEME, "Use the theme of my computer", R.drawable.ic_moon_02, settings, model,
            "While the appearance is set to System", settings.themeMode == ThemeMode.SYSTEM,
        )
        Toggled(
            Toggle.REDUCE_MOTION, "Reduce motion", R.drawable.ic_repeat, settings, model,
            "Keeps the arcade demo still and the buttons calm",
        )
        Toggled(Toggle.HAPTICS, "Touch feedback", R.drawable.ic_flash, settings, model)
        Label(
            "Text size", Modifier.padding(start = Size.medium, top = Size.small), Type.body, Krad.colors.strong,
        )
        Segments(
            TextSize.entries, settings.preferences.text(), { it.label }, model::sizeText, Modifier.padding(Size.small),
        )
    }
}

@Composable
private fun Home(settings: SettingsState, model: SettingsViewModel) {
    val preferences = settings.preferences
    Group("Home") {
        Toggled(Toggle.ARCADE, "Arcade on Home", R.drawable.ic_play_circle, settings, model)
        if (preferences.has(Toggle.ARCADE)) {
            Menu({ open ->
                SettingRow("Game", R.drawable.ic_grid_view, value = preferences.game().label, onClick = open)
            }) { close ->
                ArcadeGame.entries.forEach { game ->
                    MenuItem(game.label, {
                        model.play(game)
                        close()
                    }, "Best ${preferences.bestOf(game)}", game == preferences.game())
                }
            }
            if (preferences.best().isNotEmpty()) {
                SettingRow("Clear best scores", R.drawable.ic_cancel_01, danger = true, onClick = model::clearScores)
            }
        }
        Toggled(
            Toggle.SUGGESTIONS, "Suggestions", R.drawable.ic_ai_magic, settings, model, "Prompts to start from",
        )
    }
}

@Composable
private fun Chats(settings: SettingsState, model: SettingsViewModel) {
    val mode = settings.preferences.mode()
    Group("Chats") {
        Menu({ open ->
            SettingRow(
                "New chats start in", R.drawable.ic_key_01, detail = mode?.label ?: COMPUTER_MODE, onClick = open,
            )
        }) { close ->
            (listOf(null) + PermissionMode.entries).forEach { option ->
                MenuItem(option?.label ?: COMPUTER_MODE, {
                    model.startIn(option)
                    close()
                }, option?.meaning.orEmpty(), option == mode)
            }
        }
        Toggled(
            Toggle.ENTER_SENDS, "Enter sends", R.drawable.ic_arrow_turn_backward, settings, model,
            "Otherwise Enter starts a new line and Ctrl+Enter sends",
        )
        Toggled(
            Toggle.TOOL_DETAILS, "Show tool details", R.drawable.ic_command_line, settings, model,
            "Opens commands, edits and their output from the start",
        )
        Toggled(
            Toggle.KEEP_AWAKE, "Keep the screen on", R.drawable.ic_idea_01, settings, model,
            "While Krad is open and an agent is working",
        )
    }
}

@Composable
private fun Privacy(settings: SettingsState, model: SettingsViewModel) {
    Group(
        "Privacy",
        "Conversations, requests and drafts stay in memory and are gone when the app closes. " +
            "Pairings are encrypted on this device.",
    ) {
        Toggled(
            Toggle.APP_LOCK, "Lock Krad", R.drawable.ic_square_lock_02, settings, model,
            if (settings.canLock) {
                "Asks for your fingerprint, face or screen lock when you come back"
            } else {
                "Set a screen lock on this device first"
            },
            settings.canLock,
        )
        Toggled(
            Toggle.HIDDEN_SCREEN, "Hide the screen", R.drawable.ic_cancel_circle, settings, model,
            "Blocks screenshots and the preview in recent apps",
        )
    }
}

@Composable
private fun About(settings: SettingsState) {
    Label(
        "Krad for Android ${settings.version}", Modifier.fillMaxWidth().padding(horizontal = Size.medium),
        Type.caption, Krad.colors.muted,
    )
}
