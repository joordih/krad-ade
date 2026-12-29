package dev.getkrad.ui.usage

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.livedata.observeAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size as Extent
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import dev.getkrad.presentation.usage.UsageRow
import dev.getkrad.presentation.usage.UsageViewModel
import dev.getkrad.ui.R
import dev.getkrad.ui.components.AgentMark
import dev.getkrad.ui.components.Empty
import dev.getkrad.ui.components.IconButton
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Panel
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private const val FULL = 100f
private const val TURN = 360f
private const val TOP = -90f
private val gauge = 60.dp
private val stroke = 5.dp
private val card = 300.dp

@Composable
internal fun UsageView(model: UsageViewModel, modifier: Modifier = Modifier) {
    val state by model.state().observeAsState()
    val usage = state ?: return
    LazyVerticalGrid(
        GridCells.Adaptive(card), modifier.fillMaxSize(), rememberLazyGridState(),
        PaddingValues(Size.large, Size.small, Size.large, Krad.clearance + Size.large),
        verticalArrangement = Arrangement.spacedBy(Size.medium),
        horizontalArrangement = Arrangement.spacedBy(Size.medium),
    ) {
        item(key = "about", span = { GridItemSpan(maxLineSpan) }) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Label("Remaining capacity", Modifier.weight(1f), Type.small, Krad.colors.subtle)
                if (usage.canRefresh) {
                    IconButton(R.drawable.ic_refresh, "Refresh plan usage", model::reload, tone = Tone.QUIET)
                }
            }
        }
        if (usage.agents.isEmpty()) {
            item(key = "none", span = { GridItemSpan(maxLineSpan) }) {
                Empty(
                    R.drawable.ic_target_02, "No limits yet",
                    "The plan limits of your agents show up here once your computer has read them.",
                )
            }
        }
        items(usage.agents) { Card(it) }
    }
}

@Composable
private fun Card(row: UsageRow) {
    Panel {
        Row(
            Modifier.padding(bottom = Size.small), Arrangement.spacedBy(Size.small), Alignment.CenterVertically,
        ) {
            AgentMark(row.harness, size = Size.icon)
            Label(row.agent, Modifier.weight(1f), Type.strong, Krad.colors.strong, 1)
            Label(row.plan, style = Type.small, color = Krad.colors.muted, lines = 1)
        }
        row.problem?.let { Label(it, style = Type.small, color = Krad.colors.attention) }
        row.windows.forEach { Capacity(it) }
    }
}

@Composable
private fun Capacity(window: UsageRow.Window) {
    Row(
        Modifier.padding(vertical = Size.tiny)
            .clearAndSetSemantics {
                contentDescription = "${window.name}, ${window.left}% left. ${window.resets}"
            },
        Arrangement.spacedBy(Size.large), Alignment.CenterVertically,
    ) {
        Gauge(window)
        Column(verticalArrangement = Arrangement.spacedBy(Size.hair)) {
            Label(window.name, style = Type.strong, color = Krad.colors.strong)
            Label("${window.left}% left", style = Type.small, color = Krad.colors.subtle)
            if (window.resets.isNotEmpty()) Label(window.resets, style = Type.small, color = Krad.colors.muted)
        }
    }
}

@Composable
private fun Gauge(window: UsageRow.Window) {
    val colors = Krad.colors
    val color = when (window.level) {
        UsageRow.Level.PLENTY -> colors.success
        UsageRow.Level.LOW -> colors.attention
        UsageRow.Level.NONE -> colors.error
    }
    val left by animateFloatAsState(window.left / FULL, label = "capacity")
    Box(Modifier.size(gauge), Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val line = Stroke(stroke.toPx(), cap = StrokeCap.Round)
            val half = line.width / 2
            val ring = Extent(size.width - line.width, size.height - line.width)
            drawArc(colors.chip, 0f, TURN, false, Offset(half, half), ring, style = line)
            drawArc(color, TOP, TURN * left, false, Offset(half, half), ring, style = line)
        }
        Label("${window.left}%", style = Type.badge, color = colors.strong)
    }
}
