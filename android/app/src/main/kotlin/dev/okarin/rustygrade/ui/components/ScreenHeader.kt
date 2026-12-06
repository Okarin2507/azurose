package dev.okarin.rustygrade.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space

/**
 * Material 3 screen title row with an optional back button, secondary [status] line under the
 * title (counts, state), and trailing [actions].
 */
@Composable
fun ScreenHeader(
    title: String,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
    status: String? = null,
    actions: @Composable () -> Unit = {},
) {
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = Dimens.HeaderHeight)
            .padding(start = if (onBack != null) Space.Xs else Space.Gutter, end = Space.Xs, top = Space.Compact, bottom = Space.Compact),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.S),
    ) {
        if (onBack != null) {
            Box(
                Modifier.size(Dimens.Touch).clip(AppRadii.icon).pressable(pressedScale = 0.9f, onClick = onBack),
                contentAlignment = Alignment.Center,
            ) {
                Icon(AppIcons.ArrowBack, "Back", tint = AppColors.Text, modifier = Modifier.size(Dimens.IconM))
            }
        }
        Column(Modifier.weight(1f)) {
            Text(
                title,
                color = AppColors.Text,
                style = AppType.ScreenTitle,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (status != null) {
                Text(
                    status,
                    color = AppColors.Positive,
                    style = AppType.Section,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        actions()
    }
}

/** Centered note for empty lists. */
@Composable
fun EmptyMessage(text: String, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().padding(Space.Xxxl), contentAlignment = Alignment.Center) {
        Text(
            text,
            color = AppColors.TextDim,
            style = AppType.Status,
            textAlign = TextAlign.Center,
        )
    }
}
