package dev.getkrad.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import dev.getkrad.ui.R
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val narrowest = 220.dp
private val widest = 320.dp
private val tallest = 400.dp
private val lift = 16.dp

private class BesideAnchor(private val gap: Int) : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize,
    ): IntOffset {
        val start = if (anchorBounds.center.x > windowSize.width / 2) {
            anchorBounds.right - popupContentSize.width
        } else {
            anchorBounds.left
        }
        val below = anchorBounds.bottom + gap
        val fits = below + popupContentSize.height <= windowSize.height
        val top = if (fits) below else anchorBounds.top - gap - popupContentSize.height
        return IntOffset(
            start.coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0)),
            top.coerceIn(0, (windowSize.height - popupContentSize.height).coerceAtLeast(0)),
        )
    }
}

@Composable
internal fun Menu(
    anchor: @Composable (open: () -> Unit) -> Unit,
    modifier: Modifier = Modifier,
    items: @Composable ColumnScope.(close: () -> Unit) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val gap = with(LocalDensity.current) { Size.tiny.roundToPx() }
    Box(modifier) {
        anchor { open = true }
        if (open) {
            Popup(remember(gap) { BesideAnchor(gap) }, { open = false }, PopupProperties(focusable = true)) {
                Column(
                    Modifier
                        .padding(Size.small)
                        .shadow(lift, Shape.large)
                        .background(Krad.colors.surface, Shape.large)
                        .border(Size.hair, Krad.colors.chip, Shape.large)
                        .widthIn(narrowest, widest)
                        .width(IntrinsicSize.Max)
                        .heightIn(max = tallest)
                        .verticalScroll(rememberScrollState())
                        .padding(Size.small),
                ) { items { open = false } }
            }
        }
    }
}

@Composable
internal fun MenuTitle(text: String) {
    Label(text, Modifier.padding(horizontal = Size.medium, vertical = Size.tiny), Type.caption, Krad.colors.muted)
}

@Composable
internal fun MenuItem(
    text: String,
    onClick: () -> Unit,
    detail: String = "",
    chosen: Boolean? = null,
    danger: Boolean = false,
    leading: (@Composable () -> Unit)? = null,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Size.touch)
            .pressable(role = if (chosen == null) Role.Button else Role.RadioButton, onClick = onClick)
            .semantics { if (chosen != null) selected = chosen }
            .padding(horizontal = Size.medium, vertical = Size.small),
        Arrangement.spacedBy(Size.medium), Alignment.CenterVertically,
    ) {
        leading?.invoke()
        Column(Modifier.weight(1f)) {
            Label(text, style = Type.strong, color = if (danger) Krad.colors.error else Krad.colors.strong, lines = 2)
            if (detail.isNotEmpty()) Label(detail, style = Type.small, color = Krad.colors.muted)
        }
        if (chosen == true) Icon(R.drawable.ic_tick_02, tint = Krad.colors.strong, size = Size.smallIcon)
    }
}
