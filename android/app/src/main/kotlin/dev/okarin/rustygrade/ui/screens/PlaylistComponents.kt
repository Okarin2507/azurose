package dev.okarin.rustygrade.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import dev.okarin.rustygrade.ui.components.AppTextField
import dev.okarin.rustygrade.ui.components.Cover
import dev.okarin.rustygrade.ui.components.IconTap
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.withAlpha
import java.util.Locale

/** Square block holding an icon, used as the "cover" of Favorites and smart playlists. */
@Composable
internal fun IconBlock(icon: ImageVector, tint: Color, size: Dp, modifier: Modifier = Modifier) {
    val shape = AppRadii.cover
    Box(
        modifier
            .size(size)
            .clip(shape)
            .background(AppColors.Card, shape)
            .background(tint.withAlpha(Alpha.Wash), shape),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, null, tint = tint, modifier = Modifier.size(size * 0.4f))
    }
}

/** Playlist cover in a row, framed by the shared cover shape. */
@Composable
internal fun FramedCover(path: String?, size: Dp, modifier: Modifier = Modifier) {
    Cover(path, modifier, size = size, bordered = true)
}

/** Dropdown of `(key, label)` options styled like [AppTextField]; highlights while open. */
@Composable
internal fun AppDropdown(
    options: List<Pair<String, String>>,
    selectedKey: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(false) }
    val label = options.firstOrNull { it.first == selectedKey }?.second ?: selectedKey
    val shape = AppRadii.field
    Box(modifier) {
        Row(
            Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(AppColors.Field, shape)
                .border(BorderStroke(Dimens.Stroke, if (open) AppColors.Primary else AppColors.Line), shape)
                .clickable { open = true }
                .heightIn(min = Dimens.FieldHeight)
                .padding(horizontal = Space.M),
            horizontalArrangement = Arrangement.spacedBy(Space.S),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                label,
                modifier = Modifier.weight(1f),
                color = if (open) AppColors.Primary else AppColors.Text,
                style = AppType.Input,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Icon(AppIcons.ExpandMore, null, tint = if (open) AppColors.Primary else AppColors.TextDim, modifier = Modifier.size(Dimens.IconS))
        }
        DropdownMenu(
            expanded = open,
            onDismissRequest = { open = false },
            shape = AppRadii.menu,
            containerColor = AppColors.Raised,
        ) {
            options.forEach { (key, text) ->
                DropdownMenuItem(
                    text = {
                        Text(
                            text,
                            color = if (key == selectedKey) AppColors.Primary else AppColors.Text,
                            style = if (key == selectedKey) AppType.RowTitleActive else AppType.RowTitle,
                        )
                    },
                    onClick = {
                        open = false
                        onSelect(key)
                    },
                )
            }
        }
    }
}

/** Dialog asking for a playlist name; the confirm button is disabled while the name is blank. */
@Composable
internal fun NameDialog(
    title: String,
    initial: String,
    confirmLabel: String,
    placeholder: String = "Playlist name",
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var name by remember { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        shape = AppRadii.dialog,
        containerColor = AppColors.Raised,
        title = {
            Text(
                title,
                color = AppColors.Primary,
                style = AppType.ScreenTitle,
            )
        },
        text = { AppTextField(name, { name = it }, Modifier.fillMaxWidth(), placeholder = placeholder) },
        confirmButton = {
            val ok = name.isNotBlank()
            TextButton(onClick = { onConfirm(name.trim()) }, enabled = ok) {
                Text(confirmLabel, color = if (ok) AppColors.Primary else AppColors.TextMute, style = AppType.Button)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = AppColors.TextDim, style = AppType.Button) }
        },
    )
}

/** `1h 23m` / `45m` for a total length in seconds. */
internal fun totalLabel(seconds: Double): String {
    val minutes = (seconds / 60).toLong().coerceAtLeast(0)
    val h = minutes / 60
    val m = minutes % 60
    return if (h > 0) "${h}h %02dm".format(Locale.US, m) else "${m}m"
}

/** Inline banner for playlist import/export status shared between [PlaylistsScreen] and [PlaylistDetailScreen]. */
@Composable
internal fun IoStatusBanner(message: String, accent: Color, onDismiss: (() -> Unit)?, danger: Boolean = false) {
    val shape = AppRadii.card
    val background = if (danger) AppColors.ErrorContainer else AppColors.Surface
    val foreground = if (danger) AppColors.OnErrorContainer else accent
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Space.Gutter, vertical = Space.Xs)
            .clip(shape)
            .background(background, shape)
            .then(if (danger) Modifier else Modifier.border(BorderStroke(Dimens.Stroke, accent), shape))
            .padding(start = Space.M, top = Space.S, bottom = Space.S, end = if (onDismiss != null) Space.Xs else Space.M),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.S),
    ) {
        Text(
            message,
            modifier = Modifier.weight(1f),
            color = foreground,
            style = AppType.Body,
        )
        if (onDismiss != null) {
            IconTap(AppIcons.Close, "Dismiss", foreground, iconSize = Dimens.IconS, onClick = onDismiss)
        }
    }
}

/**
 * Maps a drag/move `[fromVisible] -> [toVisible]` over resolved [visibleIds] onto indices in
 * [rawIds], which may still include unindexed or offline track IDs.
 */
internal fun resolveRawMoveIndices(
    rawIds: List<String>,
    visibleIds: List<String>,
    fromVisible: Int,
    toVisible: Int,
): Pair<Int, Int>? {
    if (fromVisible == toVisible) return null
    if (fromVisible !in visibleIds.indices || toVisible !in visibleIds.indices) return null
    val fromTarget = visibleIds[fromVisible]
    val toTarget = visibleIds[toVisible]
    val fromOccurrence = visibleIds.take(fromVisible + 1).count { it == fromTarget }
    val toOccurrence = visibleIds.take(toVisible + 1).count { it == toTarget }
    val rawFrom = nthIndexOf(rawIds, fromTarget, fromOccurrence) ?: return null
    val rawTo = nthIndexOf(rawIds, toTarget, toOccurrence) ?: return null
    return if (rawFrom == rawTo) null else rawFrom to rawTo
}

private fun nthIndexOf(list: List<String>, target: String, n: Int): Int? {
    var seen = 0
    list.forEachIndexed { index, value ->
        if (value == target) {
            seen++
            if (seen == n) return index
        }
    }
    return null
}
