package dev.getkrad.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import dev.getkrad.domain.preferences.Toggle
import dev.getkrad.presentation.chat.AgentOptions
import dev.getkrad.ui.R
import dev.getkrad.ui.components.IconButton
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.PlainField
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun Composer(
    text: String,
    onType: (String) -> Unit,
    hint: String,
    options: AgentOptions?,
    actions: OptionActions,
    canSend: Boolean,
    canSteer: Boolean,
    sending: Boolean,
    onSend: () -> Unit,
    modifier: Modifier = Modifier,
    blocked: String? = null,
    onInterrupt: (() -> Unit)? = null,
) {
    val ready = canSend && text.isNotBlank()
    val enterSends = Krad.preferences.has(Toggle.ENTER_SENDS)
    Column(modifier.fillMaxWidth().background(Krad.colors.surface, Shape.card).padding(Size.small)) {
        if (blocked != null) {
            Label(blocked, Modifier.padding(horizontal = Size.small), Type.small, Krad.colors.attention)
        }
        PlainField(
            text, onType, hint, hint,
            Modifier
                .fillMaxWidth()
                .heightIn(min = Size.touch, max = Size.composer)
                .padding(horizontal = Size.small, vertical = Size.medium)
                .onPreviewKeyEvent { event ->
                    val sends = event.key == Key.Enter && (event.isCtrlPressed || enterSends && !event.isShiftPressed)
                    if (sends && event.type == KeyEventType.KeyDown && ready) onSend()
                    sends
                },
            options = KeyboardOptions(
                KeyboardCapitalization.Sentences, imeAction = if (enterSends) ImeAction.Send else ImeAction.Default,
            ),
            actions = KeyboardActions(onSend = { if (ready) onSend() }),
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f)) { if (options != null) OptionsBar(options, actions, canSteer) }
            if (onInterrupt != null) {
                IconButton(
                    R.drawable.ic_stop_circle, "Stop the agent", onInterrupt, enabled = canSteer, tone = Tone.DANGER,
                )
            }
            if (sending) {
                Spinner(Modifier.padding(Size.large))
            } else {
                IconButton(R.drawable.ic_arrow_up_01, "Send", onSend, enabled = ready, tone = Tone.PRIMARY)
            }
        }
    }
}
