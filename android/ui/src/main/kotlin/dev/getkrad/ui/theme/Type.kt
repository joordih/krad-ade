package dev.getkrad.ui.theme

import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import dev.getkrad.ui.R

internal object Type {
    val inter = FontFamily(
        Font(R.font.inter_regular),
        Font(R.font.inter_medium, FontWeight.Medium),
        Font(R.font.inter_semibold, FontWeight.SemiBold),
        Font(R.font.inter_italic, style = FontStyle.Italic),
    )
    val mono = FontFamily(Font(R.font.plex_mono_regular), Font(R.font.plex_mono_medium, FontWeight.Medium))

    val display = TextStyle(
        fontFamily = inter, fontWeight = FontWeight.SemiBold, fontSize = 28.sp, lineHeight = 34.sp,
        letterSpacing = (-0.4).sp,
    )
    val title = TextStyle(
        fontFamily = inter, fontWeight = FontWeight.SemiBold, fontSize = 18.sp, lineHeight = 24.sp,
        letterSpacing = (-0.2).sp,
    )
    val body = TextStyle(fontFamily = inter, fontSize = 15.sp, lineHeight = 23.sp)
    val strong = body.copy(fontWeight = FontWeight.Medium)
    val small = TextStyle(fontFamily = inter, fontSize = 13.sp, lineHeight = 18.sp)
    val smallStrong = small.copy(fontWeight = FontWeight.Medium)
    val caption = TextStyle(fontFamily = inter, fontWeight = FontWeight.Medium, fontSize = 12.sp, lineHeight = 16.sp)
    val badge = TextStyle(
        fontFamily = inter, fontWeight = FontWeight.SemiBold, fontSize = 11.sp, lineHeight = 14.sp,
    )
    val matrix = TextStyle(fontFamily = mono, fontSize = 12.sp, lineHeight = 16.sp)
    val code = TextStyle(fontFamily = mono, fontSize = 13.sp, lineHeight = 20.sp)
}
