package dev.getkrad.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.getkrad.ui.theme.Krad
import dev.getkrad.ui.theme.Shape
import dev.getkrad.ui.theme.Size
import dev.getkrad.ui.theme.Type

private val tallest = 160.dp

@Composable
internal fun PlainField(
    value: String,
    onChange: (String) -> Unit,
    description: String,
    hint: String,
    modifier: Modifier = Modifier,
    style: TextStyle = Type.body,
    singleLine: Boolean = false,
    enabled: Boolean = true,
    options: KeyboardOptions = KeyboardOptions.Default,
    actions: KeyboardActions = KeyboardActions.Default,
) {
    BasicTextField(
        value, onChange, modifier.semantics { contentDescription = description }, enabled,
        textStyle = style.copy(color = Krad.colors.strong), keyboardOptions = options, keyboardActions = actions,
        singleLine = singleLine, cursorBrush = SolidColor(Krad.colors.accent),
    ) { field ->
        Box(contentAlignment = Alignment.CenterStart) {
            if (value.isEmpty()) Label(hint, style = style, color = Krad.colors.muted, lines = 1)
            field()
        }
    }
}

@Composable
internal fun Field(
    name: String,
    value: String,
    onChange: (String) -> Unit,
    hint: String,
    modifier: Modifier = Modifier,
    style: TextStyle = Type.body,
    singleLine: Boolean = false,
    maxHeight: Dp = tallest,
    enabled: Boolean = true,
    options: KeyboardOptions = KeyboardOptions.Default,
    actions: KeyboardActions = KeyboardActions.Default,
) {
    var focused by remember { mutableStateOf(false) }
    Column(modifier, Arrangement.spacedBy(Size.tiny)) {
        if (name.isNotEmpty()) Label(name, style = Type.smallStrong, color = Krad.colors.subtle)
        PlainField(
            value, onChange, name.ifEmpty { hint }, hint,
            Modifier
                .fillMaxWidth()
                .onFocusChanged { focused = it.isFocused }
                .background(Krad.colors.surface, Shape.medium)
                .border(Size.hair, if (focused) Krad.colors.accent else Krad.colors.chip, Shape.medium)
                .heightIn(min = Size.touch, max = maxHeight)
                .padding(horizontal = Size.medium, vertical = Size.medium),
            style, singleLine, enabled, options, actions,
        )
    }
}
