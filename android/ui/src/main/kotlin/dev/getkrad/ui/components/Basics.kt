package dev.getkrad.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import dev.getkrad.ui.R
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private const val TURN = 360f
private const val TURN_MILLIS = 1100

@Composable
internal fun Label(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = Type.body,
    color: Color = Krad.colors.text,
    lines: Int = Int.MAX_VALUE,
) {
    BasicText(
        text, modifier, style.copy(color = color), maxLines = lines,
        overflow = if (lines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis,
    )
}

@Composable
internal fun Heading(text: String, modifier: Modifier = Modifier) {
    Label(
        text, modifier.padding(top = Size.large, bottom = Size.tiny).semantics { heading() }, Type.smallStrong,
        Krad.colors.muted,
    )
}

@Composable
internal fun Icon(
    @DrawableRes id: Int,
    modifier: Modifier = Modifier,
    tint: Color = Krad.colors.subtle,
    size: Dp = Size.icon,
    description: String? = null,
) {
    Image(painterResource(id), description, modifier.size(size), colorFilter = ColorFilter.tint(tint))
}

@Composable
internal fun Spinner(modifier: Modifier = Modifier, size: Dp = Size.smallIcon, tint: Color = Krad.colors.info) {
    val turning = rememberInfiniteTransition(label = "spinner")
    val angle by turning.animateFloat(
        0f, TURN, infiniteRepeatable(tween(TURN_MILLIS, easing = LinearEasing)), label = "angle",
    )
    Icon(R.drawable.ic_refresh, modifier.graphicsLayer { rotationZ = angle }, tint, size)
}

@Composable
internal fun Rule(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().height(Size.hair).background(Krad.colors.chip))
}
