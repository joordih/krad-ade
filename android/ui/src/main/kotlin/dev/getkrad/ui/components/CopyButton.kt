package dev.getkrad.ui.components

import android.content.ClipData
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.LocalClipboard
import dev.getkrad.ui.R
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val CONFIRMED_MILLIS = 1600L

@Composable
internal fun CopyButton(text: String, description: String) {
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    var copied by remember { mutableStateOf(false) }
    if (copied) {
        LaunchedEffect(Unit) {
            delay(CONFIRMED_MILLIS)
            copied = false
        }
    }
    IconButton(
        if (copied) R.drawable.ic_tick_02 else R.drawable.ic_copy_01,
        if (copied) "Copied" else description,
        onClick = {
            scope.launch {
                clipboard.setClipEntry(ClipEntry(ClipData.newPlainText(description, text)))
                copied = true
            }
        },
    )
}
