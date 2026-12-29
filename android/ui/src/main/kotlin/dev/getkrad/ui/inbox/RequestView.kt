package dev.getkrad.ui.inbox

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import dev.getkrad.presentation.inbox.RequestBody
import dev.getkrad.presentation.inbox.RequestScreen
import dev.getkrad.presentation.inbox.RequestViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.chat.DiffView
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.Choice
import dev.getkrad.ui.components.CopyButton
import dev.getkrad.ui.components.Empty
import dev.getkrad.ui.components.Field
import dev.getkrad.ui.components.Heading
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Notice
import dev.getkrad.ui.components.Panel
import dev.getkrad.ui.components.Spinner
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun RequestView(model: RequestViewModel, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val request = state ?: return
    when (request.stage) {
        RequestScreen.Stage.NONE -> Unit
        RequestScreen.Stage.GONE -> Empty(
            R.drawable.ic_checkmark_circle_02, "Nothing left to decide",
            "This request was resolved or withdrawn.", modifier.fillMaxSize(),
        ) { Button("Open chat", model::openChat) }
        RequestScreen.Stage.OPEN -> Column(modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
            Column(
                Modifier.weight(1f).widthIn(max = Size.reading).verticalScroll(rememberScrollState())
                    .padding(Size.large),
                Arrangement.spacedBy(Size.medium),
            ) {
                Label(request.title, Modifier.semantics { heading() }, Type.title, Krad.colors.strong)
                Facts(request.facts)
                Body(request.body, request.actions, model)
                if (request.actions.modes.isNotEmpty()) Modes(request.actions, model)
                if (request.actions.canCorrect) Correction(model)
            }
            Answers(request, model, Modifier.widthIn(max = Size.reading).padding(Size.large, Size.small))
        }
    }
}

@Composable
private fun Facts(facts: List<RequestScreen.Fact>) {
    Column {
        facts.forEach { fact ->
            Row(Modifier.semantics(true) {}, Arrangement.spacedBy(Size.small)) {
                Label(fact.name, style = Type.small, color = Krad.colors.muted)
                Label(fact.value, style = Type.smallStrong, color = Krad.colors.subtle)
            }
        }
    }
}

@Composable
private fun Body(body: RequestBody, actions: RequestScreen.Actions, model: RequestViewModel) {
    when (body) {
        is RequestBody.Plan -> Original(body)
        is RequestBody.Operation -> {
            if (body.text.isNotBlank()) {
                Panel { SelectionContainer { Label(body.text, style = Type.code, color = Krad.colors.strong) } }
            }
            body.edits.forEach { DiffView(it) }
        }
        is RequestBody.Questions -> Questions(body, actions, model)
    }
}

@Composable
private fun Original(plan: RequestBody.Plan) {
    Panel {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Label("Original plan", Modifier.weight(1f), Type.small, Krad.colors.muted)
            CopyButton(plan.text, "Copy plan")
        }
        SelectionContainer { Label(plan.text, style = Type.code, color = Krad.colors.strong) }
    }
}

@Composable
private fun Questions(body: RequestBody.Questions, actions: RequestScreen.Actions, model: RequestViewModel) {
    val typed by model.typed().observeAsState(emptyMap())
    body.questions.forEachIndexed { index, view ->
        val question = view.question
        Panel {
            if (question.header.orEmpty().isNotEmpty()) {
                Label(question.header, style = Type.smallStrong, color = Krad.colors.muted)
            }
            Label(question.text, style = Type.strong, color = Krad.colors.strong)
            if (question.many) Label("Choose one or more", style = Type.small, color = Krad.colors.muted)
            question.options.forEach { option ->
                Choice(
                    option.label, option.label in view.picked, { model.pick(index, option.label) },
                    detail = option.description.orEmpty(), many = question.many, enabled = actions.canAnswer,
                )
            }
            Field(
                "", typed[index].orEmpty(), { model.typeAnswer(index, it) }, "Another answer",
                Modifier.fillMaxWidth(), enabled = actions.canAnswer,
            )
        }
    }
}

@Composable
private fun Modes(actions: RequestScreen.Actions, model: RequestViewModel) {
    Heading("After approving, the agent works in")
    actions.modes.forEach { mode ->
        Choice(mode.label, mode == actions.mode, { model.chooseMode(mode) }, detail = mode.meaning,
            enabled = !actions.sending)
    }
}

@Composable
private fun Correction(model: RequestViewModel) {
    val feedback by model.feedback().observeAsState("")
    Field("Ask for changes", feedback, model::typeFeedback, "What should be different?", Modifier.fillMaxWidth())
    Button("Send changes", model::askForChanges, enabled = feedback.isNotBlank())
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Answers(request: RequestScreen, model: RequestViewModel, modifier: Modifier) {
    val actions = request.actions
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(Size.small)) {
        actions.blocked?.let { Notice(it) }
        request.notice?.let { Notice(it, icon = R.drawable.ic_alert_02) }
        FlowRow(Modifier, Arrangement.spacedBy(Size.small), Arrangement.spacedBy(Size.small)) {
            val body = request.body
            if (body is RequestBody.Plan && actions.modes.isNotEmpty()) {
                Button("Approve plan", { model.approve(body) }, tone = Tone.PRIMARY, enabled = actions.canAllow)
            } else if (body is RequestBody.Questions) {
                Button("Send answer", model::answer, tone = Tone.PRIMARY, enabled = actions.canAnswer)
            } else if (actions.canAllow) {
                Button("Allow once", model::allow, tone = Tone.PRIMARY)
            }
            Button("Reject", model::deny, tone = Tone.DANGER, enabled = actions.canDeny)
            Button("Open chat", model::openChat)
            if (actions.sending) Spinner(Modifier.padding(Size.large))
        }
    }
}
