package dev.getkrad.ui.chat

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import dev.getkrad.presentation.chat.NewChatState
import dev.getkrad.presentation.chat.NewChatViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Menu
import dev.getkrad.ui.components.MenuItem
import dev.getkrad.ui.components.ProjectBadge
import dev.getkrad.ui.components.Touch
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun NewChatView(model: NewChatViewModel, modifier: Modifier = Modifier) {
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Size.large),
        Arrangement.spacedBy(Size.large, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Label("What should we work on?", style = Type.display, color = Krad.colors.strong)
        StartComposer(model, Modifier.widthIn(max = Size.home))
    }
}

@Composable
internal fun StartComposer(model: NewChatViewModel, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val prompt by model.prompt().observeAsState("")
    val shown = state ?: return
    Column(modifier) {
        ProjectPicker(shown, model)
        Composer(
            prompt, model::type, "Describe a task", shown.options,
            OptionActions(model::chooseModel, model::chooseEffort, model::chooseMode, model::chooseAgent),
            shown.canStart, !shown.starting, shown.starting, model::start, blocked = shown.notice,
        )
    }
}

@Composable
private fun ProjectPicker(state: NewChatState, model: NewChatViewModel) {
    val project = state.project
    Menu({ open ->
        Touch(
            open, Modifier.semantics(true) { contentDescription = "Project ${project?.name ?: "not chosen"}" },
            enabled = state.projects.isNotEmpty() && !state.starting,
        ) {
            Row(
                Modifier.heightIn(min = Size.control).padding(horizontal = Size.small),
                Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
            ) {
                if (project != null) ProjectBadge(project.name) else Icon(R.drawable.ic_folder_01)
                Label(project?.name ?: "No projects", style = Type.strong, color = Krad.colors.strong, lines = 1)
                if (project != null && project.place.isNotEmpty()) {
                    Label(project.place, style = Type.small, color = Krad.colors.muted, lines = 1)
                }
                Icon(R.drawable.ic_arrow_down_01, tint = Krad.colors.muted, size = Size.smallIcon)
            }
        }
    }) { close ->
        state.projects.forEach { option ->
            MenuItem(option.name, {
                model.chooseProject(option)
                close()
            }, option.place, option.key() == project?.key(), leading = { ProjectBadge(option.name) })
        }
    }
}
