package dev.getkrad.ui.markdown

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import dev.getkrad.presentation.markdown.Block
import dev.getkrad.presentation.markdown.CodeSpan
import dev.getkrad.presentation.markdown.Mark
import dev.getkrad.presentation.markdown.RichText
import dev.getkrad.ui.theme.KradColors
import dev.getkrad.ui.theme.Type

internal fun RichText.annotated(colors: KradColors): AnnotatedString = buildAnnotatedString {
    append(text)
    marks.forEach { mark ->
        val link = mark.link
        if (link == null) {
            addStyle(mark.style.span(colors), mark.start, mark.end)
        } else {
            addLink(LinkAnnotation.Url(link, TextLinkStyles(mark.style.span(colors))), mark.start, mark.end)
        }
    }
}

private fun Mark.Style.span(colors: KradColors) = when (this) {
    Mark.Style.BOLD -> SpanStyle(colors.strong, fontWeight = FontWeight.SemiBold)
    Mark.Style.ITALIC -> SpanStyle(fontStyle = FontStyle.Italic)
    Mark.Style.CODE -> SpanStyle(colors.strong, fontFamily = Type.mono, background = colors.chip)
    Mark.Style.STRIKE -> SpanStyle(textDecoration = TextDecoration.LineThrough)
    Mark.Style.LINK -> SpanStyle(colors.info, textDecoration = TextDecoration.Underline)
}

internal fun Block.Code.annotated(colors: KradColors): AnnotatedString = buildAnnotatedString {
    append(text)
    spans.forEach { span ->
        val color = when (span.kind) {
            CodeSpan.Kind.KEYWORD -> colors.keyword
            CodeSpan.Kind.STRING -> colors.string
            CodeSpan.Kind.COMMENT -> colors.comment
            CodeSpan.Kind.NUMBER -> colors.number
            CodeSpan.Kind.TYPE -> colors.type
        }
        addStyle(SpanStyle(color), span.start, span.end)
    }
}
