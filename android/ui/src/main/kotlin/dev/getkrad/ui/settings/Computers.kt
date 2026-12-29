package dev.getkrad.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import dev.getkrad.domain.connection.Computer
import dev.getkrad.domain.connection.Permission
import dev.getkrad.presentation.settings.SettingsState
import dev.getkrad.presentation.settings.SettingsViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.Choice
import dev.getkrad.ui.components.Group
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.IconButton
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.SettingRow
import dev.getkrad.ui.components.Sheet
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun Computers(settings: SettingsState, model: SettingsViewModel) {
    Group("Computers") {
        settings.computers.forEach { computer ->
            val active = computer.id() == settings.active
            Row(verticalAlignment = Alignment.CenterVertically) {
                Choice(
                    computer.name, active, { model.use(computer) }, Modifier.weight(1f),
                    if (active) "${settings.link.title} · tap to reconnect" else computer.origin,
                )
                IconButton(R.drawable.ic_cancel_01, "Remove ${computer.name}", { model.askToForget(computer) })
            }
        }
        SettingRow("Pair another computer", R.drawable.ic_add_01, onClick = model::pairAnother)
    }
    if (settings.permissions.isNotEmpty()) {
        Group("This device can", "Change it in Krad Connect on your computer.") {
            Allowed("Read sessions", Permission.READ in settings.permissions)
            Allowed("Start chats and send messages", Permission.DRIVE in settings.permissions)
            Allowed("Answer permissions", Permission.ANSWER in settings.permissions)
        }
    }
    settings.forgetting?.let { Forget(it, model) }
}

@Composable
private fun Allowed(name: String, allowed: Boolean) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .semantics(true) { stateDescription = if (allowed) "Allowed" else "Not allowed" }
            .padding(horizontal = Size.medium),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        Icon(
            if (allowed) R.drawable.ic_tick_02 else R.drawable.ic_cancel_01,
            tint = if (allowed) Krad.colors.success else Krad.colors.muted,
        )
        Label(name, color = if (allowed) Krad.colors.strong else Krad.colors.muted)
    }
}

@Composable
private fun Forget(computer: Computer, model: SettingsViewModel) {
    Sheet("Remove ${computer.name}?", { model.askToForget(null) }) {
        Column(Modifier.padding(Size.small), Arrangement.spacedBy(Size.small)) {
            Label(
                "Its pairing and themes are deleted from this device. You need a new code to connect again.",
                style = Type.small, color = Krad.colors.subtle,
            )
            Button("Remove", model::forget, tone = Tone.DANGER, wide = true)
            Button("Keep", { model.askToForget(null) }, wide = true)
        }
    }
}
