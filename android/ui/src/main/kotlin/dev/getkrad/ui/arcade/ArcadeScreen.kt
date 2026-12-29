package dev.getkrad.ui.arcade

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.lerp
import dev.getkrad.domain.arcade.Cabinet
import dev.getkrad.domain.arcade.Ink
import dev.getkrad.domain.arcade.Stage
import dev.getkrad.ui.theme.KradColors
import kotlin.math.floor

private const val CELLS_PER_DOT = 2
private const val LINE = 1f
private const val FLOOR_ALPHA = 0.05f
private const val FAINT_ALPHA = 0.14f
private const val LIT_ALPHA = 0.34f
private const val BRIGHT_ALPHA = 0.58f
private const val PLAYER_ALPHA = 0.88f

internal class Field(width: Float, widestPitch: Float) {
    private val cell = floor(minOf(width / Stage.NARROWEST, widestPitch) / CELLS_PER_DOT).coerceAtLeast(LINE)
    val pitch = cell * CELLS_PER_DOT
    val columns = Stage.columnsFitting(width, pitch)
    val left = floor((width - columns * pitch) / 2)
    val height = Stage.ROWS * pitch

    fun columnAt(x: Float) = (x - left) / pitch
}

internal class Inks(colors: KradColors) {
    val ground = colors.surface
    val floor = lerp(colors.surface, colors.strong, FLOOR_ALPHA)
    private val faint = lerp(colors.surface, colors.strong, FAINT_ALPHA)
    private val lit = lerp(colors.surface, colors.strong, LIT_ALPHA)
    private val bright = lerp(colors.surface, colors.strong, BRIGHT_ALPHA)
    private val player = lerp(colors.surface, colors.strong, PLAYER_ALPHA)

    fun of(ink: Ink): Color = when (ink) {
        Ink.CLEAR -> floor
        Ink.FAINT -> faint
        Ink.LIT -> lit
        Ink.BRIGHT -> bright
        Ink.PLAYER -> player
    }
}

@Composable
internal fun ArcadeScreen(cabinet: Cabinet, field: Field, inks: Inks, frame: State<Long>, modifier: Modifier) {
    Canvas(modifier) {
        frame.value
        clipRect {
            drawRect(inks.floor)
            cabinet.paint { column, row, side, ink ->
                drawRect(
                    inks.of(ink), Offset(field.left + column * field.pitch, row * field.pitch),
                    Size(side * field.pitch, side * field.pitch),
                )
            }
            rule(field, inks.ground)
        }
    }
}

private fun DrawScope.rule(field: Field, color: Color) {
    val step = field.pitch / CELLS_PER_DOT
    var x = field.left % step + step - LINE
    while (x < size.width) {
        drawRect(color, Offset(x, 0f), Size(LINE, size.height))
        x += step
    }
    var y = step - LINE
    while (y < size.height) {
        drawRect(color, Offset(0f, y), Size(size.width, LINE))
        y += step
    }
}
