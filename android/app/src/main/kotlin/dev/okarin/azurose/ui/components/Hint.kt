package dev.okarin.azurose.ui.components

import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipAnchorPosition
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.Dp
import dev.okarin.azurose.ui.theme.Dimens

/**
 * Shows [hint] in a plain tooltip on long-press (and on hover with a mouse) over [content].
 * Use it on every icon-only control so its meaning is one long-press away.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Hint(hint: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(TooltipAnchorPosition.Above),
        tooltip = { PlainTooltip { Text(hint) } },
        state = rememberTooltipState(),
        modifier = modifier,
        content = content,
    )
}

/** An icon button whose [label] is both its accessibility name and its long-press tooltip. */
@Composable
fun HintIconButton(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tint: Color = Color.Unspecified,
    iconSize: Dp = Dimens.IconMd,
) {
    Hint(label, modifier) {
        IconButton(onClick = onClick, enabled = enabled) {
            // Unspecified follows the button's content colour, so a disabled button dims.
            Icon(icon, contentDescription = label, tint = tint.takeOrElse { LocalContentColor.current }, modifier = Modifier.size(iconSize))
        }
    }
}
