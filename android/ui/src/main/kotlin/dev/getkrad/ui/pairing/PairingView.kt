package dev.getkrad.ui.pairing

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import dev.getkrad.domain.connection.Computer
import dev.getkrad.presentation.pairing.PairingState
import dev.getkrad.presentation.pairing.PairingViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.Field
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Notice
import dev.getkrad.ui.components.Panel
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun PairingView(model: PairingViewModel, onScan: () -> Unit, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val pairing = state ?: return
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Size.wide),
        Arrangement.spacedBy(Size.large, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        val width = Modifier.widthIn(max = Size.form).fillMaxWidth()
        when (pairing.step) {
            PairingState.Step.FORM -> Form(pairing, model, onScan, width)
            PairingState.Step.CONFIRM -> Confirm(pairing.computer, model, width)
            PairingState.Step.PAIRING -> {
                Spinner(size = Size.wide)
                Label("Pairing with ${pairing.computer.name}…", color = Krad.colors.subtle)
            }
        }
    }
}

@Composable
private fun Form(pairing: PairingState, model: PairingViewModel, onScan: () -> Unit, modifier: Modifier) {
    val address by model.address().observeAsState("")
    val code by model.code().observeAsState("")
    Label("Pair your computer", modifier.semantics { heading() }, Type.display, Krad.colors.strong)
    Label(
        "Open Krad Connect in Krad on your computer and scan the code it shows. Your agents and files stay there.",
        modifier, color = Krad.colors.subtle,
    )
    pairing.problem?.let { Notice(it, modifier, R.drawable.ic_alert_02) }
    Button("Scan the code", onScan, modifier, Tone.PRIMARY)
    Label("Or type it", modifier, Type.smallStrong, Krad.colors.muted)
    Field(
        "Address", address, model::typeAddress, "my-pc.tailnet.ts.net", modifier, singleLine = true,
        options = KeyboardOptions(
            KeyboardCapitalization.None, false, KeyboardType.Uri, ImeAction.Next,
        ),
    )
    Field(
        "Code", code, model::typeCode, "ABCD2345", modifier, Type.code, true,
        options = KeyboardOptions(
            KeyboardCapitalization.Characters, false, KeyboardType.Password, ImeAction.Done,
        ),
        actions = KeyboardActions(onDone = { model.review() }),
    )
    Button("Continue", model::review, modifier, enabled = address.isNotBlank() && code.isNotBlank())
    if (pairing.offersDemo) Button("Explore the demo", model::tryDemo, modifier)
}

@Composable
private fun Confirm(computer: Computer, model: PairingViewModel, modifier: Modifier) {
    Label("Is this your computer?", modifier.semantics { heading() }, Type.display, Krad.colors.strong)
    Panel(modifier) {
        Label(computer.name, style = Type.title, color = Krad.colors.strong)
        Label(computer.origin, style = Type.code, color = Krad.colors.subtle)
        computer.machine?.let { Label("Reached at $it", style = Type.small, color = Krad.colors.muted) }
    }
    Label(
        "Only pair a computer you trust. This device will be able to read its chats and steer its agents.",
        modifier, Type.small, Krad.colors.muted,
    )
    Button("Pair ${computer.name}", model::pair, modifier, Tone.PRIMARY)
    Button("Change", model::edit, modifier)
}
