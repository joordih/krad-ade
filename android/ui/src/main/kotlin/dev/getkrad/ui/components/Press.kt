package dev.getkrad.ui.components

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import dev.getkrad.domain.preferences.Toggle
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size

private const val PRESSED_SCALE = 0.94f
private const val ROW_SCALE = 0.985f
internal val focusWidth = 2.dp

@Composable
internal fun rememberTap(type: HapticFeedbackType = HapticFeedbackType.ContextClick): () -> Unit {
    val feedback = LocalHapticFeedback.current
    val wanted = Krad.preferences.has(Toggle.HAPTICS)
    return remember(feedback, wanted, type) { { if (wanted) feedback.performHapticFeedback(type) } }
}

@Composable
private fun Modifier.sinking(pressed: Boolean, depth: Float): Modifier {
    val scale by animateFloatAsState(
        if (pressed && !Krad.still) depth else 1f,
        spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium), label = "press",
    )
    return graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

@Composable
internal fun Modifier.pressable(
    enabled: Boolean = true,
    shape: RoundedCornerShape = Shape.medium,
    resting: Color = Color.Transparent,
    pressedColor: Color = Krad.colors.selected,
    role: Role = Role.Button,
    label: String? = null,
    holdLabel: String? = null,
    onHold: (() -> Unit)? = null,
    onClick: () -> Unit,
): Modifier {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val focused by interaction.collectIsFocusedAsState()
    val tap = rememberTap()
    return sinking(pressed, ROW_SCALE)
        .clip(shape)
        .background(if (pressed) pressedColor else resting)
        .then(if (focused) Modifier.border(focusWidth, Krad.colors.accent, shape) else Modifier)
        .combinedClickable(
            interaction, null, enabled, label, role, holdLabel, onHold,
            onClick = {
                tap()
                onClick()
            },
        )
}

@Composable
internal fun Touch(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    shape: RoundedCornerShape = Shape.round,
    role: Role = Role.Button,
    label: String? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val focused by interaction.collectIsFocusedAsState()
    val tap = rememberTap()
    Box(
        modifier
            .defaultMinSize(Size.touch, Size.touch)
            .combinedClickable(
                interaction, null, enabled, label, role,
                onClick = {
                    tap()
                    onClick()
                },
            ),
        Alignment.Center,
    ) {
        Box(
            Modifier
                .sinking(pressed, PRESSED_SCALE)
                .then(if (focused) Modifier.border(focusWidth, Krad.colors.accent, shape) else Modifier),
            Alignment.Center, content = content,
        )
    }
}
