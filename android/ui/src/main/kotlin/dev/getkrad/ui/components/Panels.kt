package dev.getkrad.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dev.getkrad.ui.R
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val sheetHeight = 620.dp

@Composable
internal fun Panel(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxWidth().background(Krad.colors.surface, Shape.large).padding(Size.large),
        Arrangement.spacedBy(Size.small), content = content,
    )
}

@Composable
internal fun Notice(
    text: String,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int = R.drawable.ic_information_circle,
    onDismiss: (() -> Unit)? = null,
) {
    Row(
        modifier
            .fillMaxWidth()
            .background(Krad.colors.panel, Shape.medium)
            .padding(start = Size.medium)
            .heightIn(min = Size.touch)
            .semantics { liveRegion = LiveRegionMode.Polite },
        Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
    ) {
        Icon(icon, tint = Krad.colors.attention, size = Size.smallIcon)
        Label(text, Modifier.weight(1f).padding(vertical = Size.small), Type.small, Krad.colors.strong)
        if (onDismiss != null) IconButton(R.drawable.ic_cancel_01, "Dismiss", onDismiss)
    }
}

@Composable
internal fun Empty(
    @DrawableRes icon: Int,
    title: String,
    detail: String,
    modifier: Modifier = Modifier,
    action: @Composable () -> Unit = {},
) {
    Column(
        modifier.fillMaxWidth().padding(Size.wide),
        Arrangement.spacedBy(Size.small, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Icon(icon, tint = Krad.colors.muted, size = Size.huge)
        Label(title, style = Type.title.copy(textAlign = TextAlign.Center), color = Krad.colors.strong)
        Label(
            detail, Modifier.widthIn(max = Size.form), Type.small.copy(textAlign = TextAlign.Center),
            Krad.colors.muted,
        )
        action()
    }
}

@Composable
internal fun Sheet(title: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Dialog(onClose, DialogProperties(usePlatformDefaultWidth = false)) {
        Box(Modifier.fillMaxSize(), Alignment.BottomCenter) {
            Column(
                Modifier
                    .padding(Size.small)
                    .navigationBarsPadding()
                    .widthIn(max = Size.form)
                    .heightIn(max = sheetHeight)
                    .fillMaxWidth()
                    .background(Krad.colors.surface, Shape.large)
                    .semantics { paneTitle = title },
            ) {
                Row(
                    Modifier.padding(start = Size.large, top = Size.small, end = Size.small),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Label(title, Modifier.weight(1f).semantics { heading() }, Type.title, Krad.colors.strong)
                    IconButton(R.drawable.ic_cancel_01, "Close", onClose)
                }
                Column(
                    Modifier.verticalScroll(rememberScrollState())
                        .padding(start = Size.small, end = Size.small, bottom = Size.large),
                    content = content,
                )
            }
        }
    }
}

@Composable
internal fun Choice(
    title: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    detail: String = "",
    many: Boolean = false,
    enabled: Boolean = true,
    leading: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .pressable(
                enabled, resting = if (selected) Krad.colors.selected else Krad.colors.surface,
                role = if (many) Role.Checkbox else Role.RadioButton, onClick = onClick,
            )
            .semantics { this.selected = selected }
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        leading?.invoke()
        Column(Modifier.weight(1f)) {
            Label(title, style = Type.strong, color = if (enabled) Krad.colors.strong else Krad.colors.disabled)
            if (detail.isNotEmpty()) Label(detail, style = Type.small, color = Krad.colors.muted)
        }
        if (selected) Icon(R.drawable.ic_tick_02, tint = Krad.colors.accent)
    }
}
