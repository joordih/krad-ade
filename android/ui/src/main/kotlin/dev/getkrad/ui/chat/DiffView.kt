package dev.getkrad.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import dev.getkrad.domain.chat.FileEdit
import dev.getkrad.domain.chat.LineChange
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.KradColors
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun DiffView(edit: FileEdit, modifier: Modifier = Modifier) {
    val colors = Krad.colors
    val lines = remember(edit, colors) { edit.annotated(colors) }
    Column(modifier.fillMaxWidth().background(colors.panel, Shape.medium).padding(Size.medium)) {
        Label(
            "${edit.path} · ${edit.added()} added, ${edit.removed()} removed", style = Type.smallStrong,
            color = colors.subtle,
        )
        BasicText(
            lines, Modifier.padding(top = Size.small).horizontalScroll(rememberScrollState()),
            Type.code.copy(color = colors.text), softWrap = false,
        )
    }
}

private fun FileEdit.annotated(colors: KradColors): AnnotatedString = buildAnnotatedString {
    lines.forEachIndexed { index, line ->
        val (sign, color) = when (line.change) {
            LineChange.ADDED -> "+ " to colors.success
            LineChange.REMOVED -> "- " to colors.error
            LineChange.KEPT -> "  " to colors.subtle
            LineChange.GAP -> "⋯ " to colors.muted
        }
        withStyle(SpanStyle(color)) { append(sign + line.text) }
        if (index < lines.size - 1) append('\n')
    }
}
