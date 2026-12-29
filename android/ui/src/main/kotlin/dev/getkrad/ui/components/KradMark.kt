package dev.getkrad.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import dev.getkrad.ui.R
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Size

@Composable
internal fun KradMark(size: Dp = Size.wide) {
    Icon(R.drawable.ic_krad, tint = Krad.colors.strong, size = size)
}
