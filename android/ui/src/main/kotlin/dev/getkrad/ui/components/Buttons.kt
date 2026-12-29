package dev.getkrad.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

internal enum class Tone { PRIMARY, QUIET, OUTLINE, DANGER }

@Composable
internal fun Button(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tone: Tone = Tone.QUIET,
    enabled: Boolean = true,
    @DrawableRes icon: Int? = null,
    wide: Boolean = false,
) {
    val colors = Krad.colors
    val fill = when {
        tone == Tone.OUTLINE -> colors.surface
        tone == Tone.PRIMARY && enabled -> colors.strong
        else -> colors.chip
    }
    val content = when {
        !enabled -> colors.disabled
        tone == Tone.PRIMARY -> colors.surface
        tone == Tone.DANGER -> colors.error
        tone == Tone.OUTLINE -> colors.subtle
        else -> colors.strong
    }
    Touch(onClick, modifier, enabled) {
        Row(
            Modifier
                .then(if (wide) Modifier.fillMaxWidth() else Modifier)
                .heightIn(min = Size.control)
                .background(fill, Shape.round)
                .border(Size.hair, if (tone == Tone.PRIMARY) Color.Transparent else colors.line, Shape.round)
                .padding(horizontal = Size.large, vertical = Size.small),
            Arrangement.spacedBy(Size.small, Alignment.CenterHorizontally),
            Alignment.CenterVertically,
        ) {
            if (icon != null) Icon(icon, tint = content, size = Size.smallIcon)
            Label(text, style = Type.smallStrong, color = content)
        }
    }
}

@Composable
internal fun IconButton(
    @DrawableRes icon: Int,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tone: Tone? = null,
) {
    val colors = Krad.colors
    val fill = when {
        tone == Tone.PRIMARY && enabled -> colors.strong
        tone == Tone.PRIMARY || tone == Tone.QUIET -> colors.chip
        else -> Color.Transparent
    }
    val tint = when {
        !enabled -> colors.disabled
        tone == Tone.PRIMARY -> colors.surface
        tone == Tone.DANGER -> colors.error
        else -> colors.subtle
    }
    Touch(onClick, modifier.semantics { contentDescription = description }, enabled) {
        Box(
            Modifier.size(Size.control).background(fill, Shape.round)
                .border(Size.hair, if (tone == Tone.QUIET) colors.line else Color.Transparent, Shape.round),
            Alignment.Center,
        ) {
            Icon(icon, tint = tint, size = Size.icon)
        }
    }
}
