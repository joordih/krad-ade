package dev.getkrad.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.getkrad.ui.R
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val trackWidth = 48.dp
private val trackHeight = 28.dp
private val thumb = 22.dp
private val inset = 3.dp
private val lift = 2.dp

@Composable
internal fun <T> Segments(
    options: List<T>,
    chosen: T?,
    label: (T) -> String,
    onChoose: (T) -> Unit,
    modifier: Modifier = Modifier,
) {
    val index = options.indexOf(chosen)
    val tap = rememberTap()
    BoxWithConstraints(
        modifier.fillMaxWidth().background(Krad.colors.well, Shape.round).padding(inset),
    ) {
        val width = maxWidth / options.size
        val start by animateDpAsState(width * index.coerceAtLeast(0), label = "segment")
        if (index >= 0) {
            Box(
                Modifier.offset(x = start).width(width).height(Size.touch)
                    .shadow(lift, Shape.round).background(Krad.colors.raised, Shape.round),
            )
        }
        Row(Modifier.selectableGroup()) {
            options.forEach { option ->
                Box(
                    Modifier
                        .weight(1f)
                        .height(Size.touch)
                        .clip(Shape.round)
                        .selectable(option == chosen, role = Role.RadioButton) {
                            tap()
                            onChoose(option)
                        },
                    Alignment.Center,
                ) {
                    Label(
                        label(option), style = Type.smallStrong, lines = 1,
                        color = if (option == chosen) Krad.colors.strong else Krad.colors.muted,
                    )
                }
            }
        }
    }
}

@Composable
private fun Track(on: Boolean, enabled: Boolean) {
    val colors = Krad.colors
    val fill by animateColorAsState(if (on && enabled) colors.success else colors.selected, label = "track")
    val start by animateDpAsState(if (on) trackWidth - thumb - inset else inset, label = "thumb")
    Box(Modifier.size(trackWidth, trackHeight).background(fill, Shape.round), Alignment.CenterStart) {
        Box(
            Modifier.offset(x = start).size(thumb).shadow(lift, Shape.round)
                .background(if (enabled) colors.onAccent else colors.muted, Shape.round),
        )
    }
}

@Composable
internal fun Group(title: String, note: String = "", content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(Size.small)) {
        Label(
            title, Modifier.padding(horizontal = Size.medium).semantics { heading() }, Type.caption,
            Krad.colors.muted,
        )
        Column(
            Modifier.fillMaxWidth().clip(Shape.large).background(Krad.colors.surface).padding(Size.tiny),
            content = content,
        )
        if (note.isNotEmpty()) {
            Label(note, Modifier.padding(horizontal = Size.medium), Type.caption, Krad.colors.muted)
        }
    }
}

@Composable
private fun SettingText(title: String, detail: String, enabled: Boolean, modifier: Modifier) {
    Column(modifier) {
        Label(title, style = Type.body, color = if (enabled) Krad.colors.strong else Krad.colors.disabled)
        if (detail.isNotEmpty()) Label(detail, style = Type.small, color = Krad.colors.muted)
    }
}

@Composable
internal fun SwitchRow(
    title: String,
    on: Boolean,
    onChange: (Boolean) -> Unit,
    @DrawableRes icon: Int,
    detail: String = "",
    enabled: Boolean = true,
) {
    val tap = rememberTap()
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .clip(Shape.medium)
            .toggleable(on, enabled, Role.Switch) {
                tap()
                onChange(it)
            }
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        Icon(icon)
        SettingText(title, detail, enabled, Modifier.weight(1f))
        Track(on, enabled)
    }
}

@Composable
internal fun SettingRow(
    title: String,
    @DrawableRes icon: Int,
    detail: String = "",
    value: String = "",
    danger: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val color = if (danger) Krad.colors.error else Krad.colors.subtle
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .pressable(enabled, onClick = onClick)
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        Icon(icon, tint = color)
        SettingText(title, detail, enabled, Modifier.weight(1f))
        if (value.isNotEmpty()) Label(value, style = Type.small, color = Krad.colors.muted, lines = 1)
        Icon(R.drawable.ic_arrow_right_01, tint = Krad.colors.muted, size = Size.smallIcon)
    }
}
