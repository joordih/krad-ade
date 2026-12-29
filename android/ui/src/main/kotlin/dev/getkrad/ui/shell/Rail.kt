package dev.getkrad.ui.shell

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import dev.getkrad.presentation.navigation.Section
import dev.getkrad.presentation.navigation.Tool
import dev.getkrad.presentation.shell.ShellState
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Icon
import dev.getkrad.ui.components.KradMark
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.pressable
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun Rail(shell: ShellState, models: KradModels, modifier: Modifier) {
    val tool = shell.place.tool().orElse(null)
    Column(modifier.padding(Size.medium), Arrangement.spacedBy(Size.tiny)) {
        Row(
            Modifier.heightIn(min = Size.touch).padding(horizontal = Size.medium),
            Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
        ) {
            KradMark()
            Label("Krad", style = Type.title, color = Krad.colors.strong)
        }
        Column(Modifier.selectableGroup(), Arrangement.spacedBy(Size.tiny)) {
            Section.entries.forEach { section ->
                val waiting = if (section == Section.INBOX) shell.waiting else 0
                RailItem(
                    section.label, section.described(waiting), section.icon(),
                    tool == null && shell.place.section == section, waiting,
                ) { models.shell.go(section) }
            }
            RailItem("Search", "Search", R.drawable.ic_search_01, tool == Tool.SEARCH, 0) {
                models.shell.use(Tool.SEARCH)
            }
        }
        Box(Modifier.weight(1f))
        RailItem("Settings", "Settings", R.drawable.ic_settings_02, tool == Tool.SETTINGS, 0) {
            models.shell.use(Tool.SETTINGS)
        }
    }
}

@Composable
private fun RailItem(
    name: String, description: String, icon: Int, selected: Boolean, waiting: Int, onClick: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .pressable(
                resting = if (selected) Krad.colors.selected else Color.Transparent, role = Role.Tab,
                onClick = onClick,
            )
            .semantics(true) {
                this.selected = selected
                contentDescription = description
            }
            .padding(horizontal = Size.medium),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        val color = if (selected) Krad.colors.strong else Krad.colors.subtle
        Icon(icon, tint = color)
        Label(name, Modifier.weight(1f), Type.strong, color, 1)
        if (waiting > 0) Badge(waiting)
    }
}
