package dev.getkrad.ui.arcade

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.changedToUpIgnoreConsumed
import androidx.compose.ui.unit.dp
import dev.getkrad.domain.arcade.Cabinet
import dev.getkrad.domain.arcade.Heading
import dev.getkrad.presentation.arcade.ArcadeViewModel
import kotlin.math.abs

private val swipe = 14.dp

internal suspend fun PointerInputScope.steer(model: ArcadeViewModel, field: Field, tap: () -> Unit) {
    val threshold = swipe.toPx()
    awaitEachGesture {
        val down = awaitFirstDown()
        if (model.state().value?.isPlaying != true) {
            if (waitForUpOrCancellation() != null) {
                tap()
                model.start()
            }
            return@awaitEachGesture
        }
        down.consume()
        val cabinet = model.cabinet()
        cabinet.act()
        cabinet.aim(field.columnAt(down.position.x))
        follow(cabinet, field, down.id, down.position, threshold)
        cabinet.release()
    }
}

private suspend fun AwaitPointerEventScope.follow(
    cabinet: Cabinet, field: Field, finger: PointerId, start: Offset, threshold: Float,
) {
    var origin = start
    while (true) {
        val change = awaitPointerEvent().changes.firstOrNull { it.id == finger } ?: return
        change.consume()
        if (change.changedToUpIgnoreConsumed()) return
        cabinet.aim(field.columnAt(change.position.x))
        val moved = change.position - origin
        if (maxOf(abs(moved.x), abs(moved.y)) >= threshold) {
            headingOf(moved).let(cabinet::turn)
            origin = change.position
        }
    }
}

private fun headingOf(moved: Offset): Heading = when {
    abs(moved.x) > abs(moved.y) -> if (moved.x > 0) Heading.RIGHT else Heading.LEFT
    moved.y > 0 -> Heading.DOWN
    else -> Heading.UP
}

internal fun steer(model: ArcadeViewModel, event: KeyEvent): Boolean {
    val cabinet = model.cabinet()
    val playing = model.state().value?.isPlaying == true
    val heading = when (event.key) {
        Key.DirectionUp -> Heading.UP
        Key.DirectionDown -> Heading.DOWN
        Key.DirectionLeft -> Heading.LEFT
        Key.DirectionRight -> Heading.RIGHT
        else -> null
    }
    val acts = event.key == Key.Spacebar || event.key == Key.Enter
    if (!acts && (heading == null || !playing)) return false
    when {
        event.type == KeyEventType.KeyUp -> cabinet.release()
        !playing -> model.start()
        heading != null -> cabinet.turn(heading)
        else -> cabinet.act()
    }
    return true
}
