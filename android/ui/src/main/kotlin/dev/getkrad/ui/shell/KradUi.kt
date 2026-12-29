package dev.getkrad.ui.shell

import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import dev.getkrad.domain.preferences.Preferences
import dev.getkrad.domain.preferences.Toggle
import dev.getkrad.presentation.arcade.ArcadeViewModel
import dev.getkrad.presentation.chat.ChatViewModel
import dev.getkrad.presentation.chat.NewChatViewModel
import dev.getkrad.presentation.home.HomeViewModel
import dev.getkrad.presentation.inbox.InboxViewModel
import dev.getkrad.presentation.inbox.RequestViewModel
import dev.getkrad.presentation.lock.LockViewModel
import dev.getkrad.presentation.pairing.PairingViewModel
import dev.getkrad.presentation.search.SearchViewModel
import dev.getkrad.presentation.sessions.SessionsViewModel
import dev.getkrad.presentation.settings.SettingsViewModel
import dev.getkrad.presentation.shell.ShellViewModel
import dev.getkrad.presentation.themes.ThemesViewModel
import dev.getkrad.presentation.usage.UsageViewModel
import dev.getkrad.ui.theme.KradTheme

class KradModels(
    internal val shell: ShellViewModel,
    internal val home: HomeViewModel,
    internal val sessions: SessionsViewModel,
    internal val chat: ChatViewModel,
    internal val newChat: NewChatViewModel,
    internal val inbox: InboxViewModel,
    internal val request: RequestViewModel,
    internal val search: SearchViewModel,
    internal val pairing: PairingViewModel,
    internal val settings: SettingsViewModel,
    internal val themes: ThemesViewModel,
    internal val usage: UsageViewModel,
    internal val arcade: ArcadeViewModel,
    internal val lock: LockViewModel,
)

interface KradHost {
    fun scanCode()

    fun pickTheme()

    fun unlock()
}

object KradUi {
    @JvmStatic
    fun mount(activity: ComponentActivity, models: KradModels, host: KradHost) {
        activity.setContent {
            val palette by models.shell.palette().observeAsState()
            val preferences by models.shell.preferences().observeAsState(Preferences.INITIAL)
            val locked by models.lock.locked().observeAsState(true)
            Window(activity, models, preferences)
            palette?.let { shown ->
                LaunchedEffect(shown.dark) {
                    val clear = Color.Transparent.toArgb()
                    val style = if (shown.dark) SystemBarStyle.dark(clear) else SystemBarStyle.light(clear, clear)
                    activity.enableEdgeToEdge(style, style)
                }
                KradTheme(shown, preferences) { if (locked) LockView(host::unlock) else Shell(models, host) }
            }
        }
    }

    @Composable
    private fun Window(activity: ComponentActivity, models: KradModels, preferences: Preferences) {
        val shell by models.shell.state().observeAsState()
        val awake = preferences.has(Toggle.KEEP_AWAKE) && shell?.working == true
        val hidden = preferences.has(Toggle.HIDDEN_SCREEN)
        LaunchedEffect(awake) { activity.mark(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON, awake) }
        LaunchedEffect(hidden) { activity.mark(WindowManager.LayoutParams.FLAG_SECURE, hidden) }
    }

    private fun ComponentActivity.mark(flag: Int, on: Boolean) = window.setFlags(if (on) flag else 0, flag)
}
