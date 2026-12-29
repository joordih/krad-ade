package dev.getkrad.ui.arcade

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.getkrad.domain.arcade.Play
import dev.getkrad.presentation.arcade.ArcadeState
import dev.getkrad.presentation.arcade.ArcadeViewModel
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Touch
import dev.getkrad.ui.components.focusWidth
import dev.getkrad.ui.components.rememberTap
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private const val NANOS = 1e9f
private const val DEMO_FRAME = 1 / 32f
private val widestPitch = 7.dp

@Composable
internal fun ArcadeView(model: ArcadeViewModel, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val arcade = state ?: return
    val frame = remember { mutableStateOf(0L) }
    val still = Krad.still && !arcade.isPlaying
    val crash = rememberTap(HapticFeedbackType.LongPress)
    Clock(model, frame, still, arcade.isPlaying)
    LaunchedEffect(arcade.play) { if (arcade.play == Play.CRASHED) crash() }
    DisposableEffect(model) { onDispose(model::leave) }
    BackHandler(arcade.play != Play.DEMO, model::leave)
    Column(modifier.fillMaxWidth().clip(Shape.large).background(Krad.colors.surface).padding(bottom = Size.small)) {
        TopLine(arcade, model)
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val density = LocalDensity.current
            val field = remember(maxWidth, density) {
                with(density) { Field(maxWidth.toPx(), widestPitch.toPx()) }.also { model.cabinet().resize(it.columns) }
            }
            Stage(arcade, model, field, frame, Modifier.height(with(density) { field.height.toDp() }))
        }
        Row(
            Modifier.padding(start = Size.large, end = Size.large, top = Size.small, bottom = Size.tiny),
            Arrangement.spacedBy(Size.medium),
        ) {
            Label(arcade.game.hint, Modifier.weight(1f), Type.matrix, Krad.colors.muted, 1)
            Label(arcade.record(), style = Type.matrix, color = Krad.colors.subtle, lines = 1)
        }
    }
}

@Composable
private fun Clock(model: ArcadeViewModel, frame: MutableState<Long>, still: Boolean, playing: Boolean) {
    LaunchedEffect(model, still, playing) {
        var last = 0L
        while (!still) {
            withInfiniteAnimationFrameNanos { now ->
                val seconds = (now - last) / NANOS
                if (last == 0L) {
                    last = now
                } else if (playing || seconds >= DEMO_FRAME) {
                    model.frame(seconds)
                    last = now
                    frame.value = now
                }
            }
        }
    }
}

@Composable
private fun TopLine(arcade: ArcadeState, model: ArcadeViewModel) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = Size.touch).padding(start = Size.large, end = Size.small),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Label(arcade.game.label.lowercase(), Modifier.weight(1f), Type.matrix, Krad.colors.strong, 1)
        val demo = arcade.play == Play.DEMO
        if (!demo) Label(arcade.score(), style = Type.matrix, color = Krad.colors.strong, lines = 1)
        Touch(if (demo) model::next else model::leave) {
            Label(
                if (demo) "next game ›" else "leave ×", Modifier.padding(horizontal = Size.small),
                Type.matrix, Krad.colors.subtle, 1,
            )
        }
    }
}

@Composable
private fun Stage(
    arcade: ArcadeState, model: ArcadeViewModel, field: Field, frame: MutableState<Long>, modifier: Modifier,
) {
    val colors = Krad.colors
    val inks = remember(colors) { Inks(colors) }
    val tap = rememberTap()
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    Box(
        modifier
            .fillMaxWidth()
            .semantics(true) {
                role = Role.Button
                contentDescription = "Play ${arcade.game.label}"
                onClick {
                    model.start()
                    true
                }
            }
            .onKeyEvent { steer(model, it) }
            .focusable(interactionSource = interaction)
            .then(if (focused) Modifier.border(focusWidth, colors.accent) else Modifier)
            .then(if (arcade.isPlaying) Modifier.systemGestureExclusion() else Modifier)
            .pointerInput(model, field) { steer(model, field, tap) },
        Alignment.Center,
    ) {
        ArcadeScreen(model.cabinet(), field, inks, frame, Modifier.matchParentSize())
        val caption = when (arcade.play) {
            Play.DEMO -> "[ take control ]"
            Play.CRASHED -> "[ game over · tap to play again ]"
            Play.PLAYING -> return@Box
        }
        Label(
            caption, Modifier.background(colors.surface).padding(horizontal = Size.medium, vertical = Size.tiny),
            Type.matrix, colors.subtle, 1,
        )
    }
}
