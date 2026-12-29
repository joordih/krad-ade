package dev.getkrad.ui.markdown

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.getkrad.presentation.markdown.Block
import dev.getkrad.presentation.markdown.RichText
import dev.getkrad.ui.components.CopyButton
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Rule
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val quoteBar = 3.dp
private val marker = 26.dp
private val cell = 168.dp
private val headingSizes = listOf(22.sp, 19.sp, 17.sp)

@Composable
internal fun MarkdownView(blocks: List<Block>, modifier: Modifier = Modifier) {
    Column(modifier, Arrangement.spacedBy(Size.medium)) { blocks.forEach { BlockView(it) } }
}

@Composable
private fun BlockView(block: Block) {
    when (block) {
        is Block.Paragraph -> RichLabel(block.text)
        is Block.Heading -> RichLabel(
            block.text,
            Modifier.semantics { heading() },
            Type.title.copy(fontSize = headingSizes.getOrElse(block.level - 1) { Type.body.fontSize }),
        )
        is Block.Code -> CodeView(block)
        is Block.Quote -> Row(Modifier.height(IntrinsicSize.Min), Arrangement.spacedBy(Size.medium)) {
            Box(Modifier.width(quoteBar).fillMaxHeight().background(Krad.colors.chip, Shape.round))
            MarkdownView(block.blocks)
        }
        is Block.Listing -> Column(verticalArrangement = Arrangement.spacedBy(Size.small)) {
            block.items.forEach { item ->
                Row {
                    Label(item.marker, Modifier.width(marker), color = Krad.colors.muted)
                    MarkdownView(item.blocks, Modifier.weight(1f))
                }
            }
        }
        is Block.Table -> TableView(block)
        is Block.Rule -> Rule()
    }
}

@Composable
private fun RichLabel(text: RichText, modifier: Modifier = Modifier, style: TextStyle = Type.body) {
    val colors = Krad.colors
    val shown = remember(text, colors) { text.annotated(colors) }
    BasicText(shown, modifier, style.copy(color = colors.text))
}

@Composable
private fun CodeView(code: Block.Code) {
    val colors = Krad.colors
    val shown = remember(code, colors) { code.annotated(colors) }
    Column(Modifier.fillMaxWidth().background(colors.panel, Shape.medium)) {
        Row(Modifier.padding(start = Size.medium), verticalAlignment = Alignment.CenterVertically) {
            Label(code.language.ifEmpty { "Code" }, Modifier.weight(1f), Type.small, colors.muted, 1)
            CopyButton(code.text, "Copy code")
        }
        Box(
            Modifier.horizontalScroll(rememberScrollState())
                .padding(start = Size.medium, end = Size.medium, bottom = Size.medium),
        ) { BasicText(shown, style = Type.code.copy(color = colors.text), softWrap = false) }
    }
}

@Composable
private fun TableView(table: Block.Table) {
    Column(
        Modifier.horizontalScroll(rememberScrollState()).border(Size.hair, Krad.colors.chip, Shape.medium),
    ) {
        table.rows.forEachIndexed { index, row ->
            Row(Modifier.background(if (index == 0) Krad.colors.panel else Krad.colors.surface, Shape.small)) {
                row.forEach { text ->
                    val weight = if (index == 0) FontWeight.Medium else FontWeight.Normal
                    RichLabel(text, Modifier.width(cell).padding(Size.small), Type.small.copy(fontWeight = weight))
                }
            }
        }
    }
}
