package dev.getkrad.ui.theme

import android.animation.ValueAnimator
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.getkrad.domain.preferences.Preferences
import dev.getkrad.domain.preferences.Toggle
import dev.getkrad.domain.themes.Palette
import dev.getkrad.domain.themes.ThemeColor

private const val OPAQUE = 0xFF000000.toInt()
private const val SELECTION_ALPHA = 0.3f
private const val LINE_ALPHA = 0.1f

internal fun ThemeColor.paint(): Color = Color(OPAQUE or rgb)

@Immutable
internal class KradColors(palette: Palette) {
    val dark = palette.dark
    val backdrop = palette.backdrop.paint()
    val backdropEnd = palette.backdropEnd.paint()
    val strong = palette.textStrong.paint()
    val text = palette.text.paint()
    val subtle = palette.textSubtle.paint()
    val muted = palette.textMuted.paint()
    val disabled = palette.textDisabled.paint()
    val surface = palette.surface.paint()
    val selected = palette.selectedRow.paint()
    val panel = palette.panel.paint()
    val chip = palette.chip.paint()
    val line = strong.copy(alpha = LINE_ALPHA)
    val well = if (dark) panel else chip
    val raised = if (dark) chip else surface
    val accent = palette.accent.paint()
    val accentPressed = palette.accentPressed.paint()
    val onAccent = palette.onAccent.paint()
    val attention = palette.attention.paint()
    val success = palette.success.paint()
    val error = palette.error.paint()
    val info = palette.info.paint()
    val keyword = palette.code.keyword.paint()
    val string = palette.code.string.paint()
    val comment = palette.code.comment.paint()
    val number = palette.code.number.paint()
    val type = palette.code.type.paint()
}

private val LocalColors = staticCompositionLocalOf<KradColors> { error("KradTheme is missing") }

private val LocalPreferences = staticCompositionLocalOf { Preferences.INITIAL }

private val LocalClearance = compositionLocalOf { 0.dp }

internal object Krad {
    val colors: KradColors
        @Composable @ReadOnlyComposable
        get() = LocalColors.current

    val preferences: Preferences
        @Composable @ReadOnlyComposable
        get() = LocalPreferences.current

    val clearance: Dp
        @Composable @ReadOnlyComposable
        get() = LocalClearance.current

    val still: Boolean
        @Composable @ReadOnlyComposable
        get() = preferences.has(Toggle.REDUCE_MOTION) || !ValueAnimator.areAnimatorsEnabled()
}

@Composable
internal fun Clearance(height: Dp, content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalClearance provides height, content = content)
}

@Composable
internal fun KradTheme(palette: Palette, preferences: Preferences, content: @Composable () -> Unit) {
    val colors = remember(palette) { KradColors(palette) }
    val selection = remember(colors) {
        TextSelectionColors(colors.accent, colors.accent.copy(alpha = SELECTION_ALPHA))
    }
    val screen = LocalDensity.current
    val density = Density(screen.density, screen.fontScale * preferences.text().scale)
    CompositionLocalProvider(
        LocalColors provides colors, LocalTextSelectionColors provides selection,
        LocalPreferences provides preferences, LocalDensity provides density, content = content,
    )
}
