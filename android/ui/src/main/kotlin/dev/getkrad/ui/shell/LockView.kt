package dev.getkrad.ui.shell

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.getkrad.ui.R
import dev.getkrad.ui.components.Button
import dev.getkrad.ui.components.KradMark
import dev.getkrad.ui.components.Label
import dev.getkrad.ui.components.Tone
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

@Composable
internal fun LockView(onUnlock: () -> Unit) {
    LaunchedEffect(Unit) { onUnlock() }
    Column(
        Modifier.fillMaxSize().background(Krad.colors.backdrop).windowInsetsPadding(WindowInsets.safeDrawing),
        Arrangement.spacedBy(Size.large, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        KradMark(size = Size.huge)
        Label("Krad is locked", style = Type.title, color = Krad.colors.strong)
        Button("Unlock", onUnlock, tone = Tone.PRIMARY, icon = R.drawable.ic_square_lock_02)
    }
}
