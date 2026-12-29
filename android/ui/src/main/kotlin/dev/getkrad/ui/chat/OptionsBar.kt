package dev.getkrad.ui.chat

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.getkrad.domain.agents.Effort
import dev.getkrad.domain.agents.Harness
import dev.getkrad.presentation.chat.AgentOptions
import dev.getkrad.ui.R
import dev.getkrad.ui.components.AgentMark
import dev.getkrad.ui.components.Choice
import dev.getkrad.ui.components.Heading
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Menu
import dev.getkrad.ui.components.MenuItem
import dev.getkrad.ui.components.MenuTitle
import dev.getkrad.ui.components.Sheet
import dev.getkrad.ui.components.pressable
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

internal class OptionActions(
    val model: (String) -> Unit,
    val effort: (String) -> Unit,
    val mode: (String) -> Unit,
    val agent: (Harness) -> Unit = {},
)

@Composable
internal fun OptionsBar(
    options: AgentOptions,
    actions: OptionActions,
    enabled: Boolean,
    modifier: Modifier = Modifier,
) {
    var picking by remember { mutableStateOf(false) }
    val choosable = options.agents.isNotEmpty() || options.model.offers.isNotEmpty() ||
        options.model.efforts.isNotEmpty()
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Pill(
            options.modelLabel(), "Model and effort", enabled && choosable, Modifier.weight(1f, fill = false),
            { AgentMark(options.harness) },
        ) { picking = true }
        if (options.modes.isNotEmpty()) {
            ModeMenu(options, actions, enabled, Modifier.weight(1f, fill = false))
        }
    }
    if (picking) ModelSheet(options, actions) { picking = false }
}

@Composable
private fun ModeMenu(options: AgentOptions, actions: OptionActions, enabled: Boolean, modifier: Modifier) {
    Menu({ open ->
        Pill(options.modeLabel(), "Permission mode", enabled, Modifier, {}, open)
    }, modifier) { close ->
        MenuTitle("Permission mode")
        options.modes.forEach { mode ->
            MenuItem(mode.label, {
                actions.mode(mode.id)
                close()
            }, mode.meaning, mode.id == options.mode)
        }
    }
}

@Composable
private fun Pill(
    text: String,
    label: String,
    enabled: Boolean,
    modifier: Modifier,
    mark: @Composable () -> Unit,
    onClick: () -> Unit,
) {
    Row(
        modifier
            .heightIn(min = Size.touch)
            .pressable(enabled, Shape.round, label = label, onClick = onClick)
            .padding(horizontal = Size.medium),
        Arrangement.spacedBy(Size.tiny), Alignment.CenterVertically,
    ) {
        mark()
        Label(
            text, Modifier.weight(1f, fill = false), Type.smallStrong,
            if (enabled) Krad.colors.subtle else Krad.colors.disabled, 1,
        )
        if (enabled) Icon(R.drawable.ic_arrow_down_01, tint = Krad.colors.muted, size = Size.medium)
    }
}

@Composable
private fun ModelSheet(options: AgentOptions, actions: OptionActions, onClose: () -> Unit) {
    Sheet("Agent and model", onClose) {
        if (options.agents.isNotEmpty()) {
            Heading("Agent", Modifier.padding(horizontal = Size.medium))
            options.agents.forEach { agent ->
                Choice(agent.name, agent.harness == options.harness, { actions.agent(agent.harness) }, leading = {
                    AgentMark(agent.harness)
                })
            }
        }
        if (options.model.offers.isNotEmpty()) {
            Heading("Model", Modifier.padding(horizontal = Size.medium))
            options.model.offers.forEach { offer ->
                Choice(
                    offer.name, offer.value == options.model.chosen, { actions.model(offer.value) },
                    detail = offer.description.orEmpty(),
                )
            }
        }
        if (options.model.efforts.isNotEmpty()) {
            Heading("Effort", Modifier.padding(horizontal = Size.medium))
            options.model.efforts.forEach { effort ->
                Choice(Effort.label(effort), effort == options.model.effort, { actions.effort(effort) })
            }
        }
    }
}
