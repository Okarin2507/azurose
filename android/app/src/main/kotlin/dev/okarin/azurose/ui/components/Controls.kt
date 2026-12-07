package dev.okarin.azurose.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.motion.pressScale
import dev.okarin.azurose.ui.motion.pressable
import dev.okarin.azurose.ui.theme.Alpha
import dev.okarin.azurose.ui.theme.AppColors
import dev.okarin.azurose.ui.theme.AppRadii
import dev.okarin.azurose.ui.theme.AppType
import dev.okarin.azurose.ui.theme.Dimens
import dev.okarin.azurose.ui.theme.Space
import dev.okarin.azurose.ui.theme.withAlpha
import kotlin.math.max

/** Mode / selection chip: Material 3 pill with secondary container fill when active. */
@Composable
fun AppChip(
    label: String,
    active: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val shape = AppRadii.control
    val borderColor = when {
        !enabled -> AppColors.LineSoft
        active -> Color.Transparent
        else -> AppColors.Line
    }
    val bgColor = when {
        !enabled -> AppColors.Surface.withAlpha(0.5f)
        active -> AppColors.ActiveContainer
        else -> AppColors.Surface
    }
    val fgColor = when {
        !enabled -> AppColors.TextMute
        active -> AppColors.OnActiveContainer
        else -> AppColors.TextDim
    }
    // The touch target is 44 dp while the ripple stays clipped to the drawn pill.
    val source = remember { MutableInteractionSource() }
    val indication = LocalIndication.current
    Box(
        modifier
            .semantics { selected = active }
            .pressScale(source, enabled, 0.95f)
            .clickable(enabled = enabled, interactionSource = source, indication = null, role = Role.Button, onClick = onClick)
            .minimumTouchTarget(),
    ) {
        Text(
            label,
            modifier = Modifier
                .clip(shape)
                .then(if (enabled) Modifier.indication(source, indication) else Modifier)
                .then(if (borderColor.alpha > 0f) Modifier.border(BorderStroke(Dimens.Stroke, borderColor), shape) else Modifier)
                .background(bgColor, shape)
                .padding(horizontal = Dimens.RowGap, vertical = Space.M),
            color = fgColor,
            style = AppType.Chip,
            maxLines = 1,
        )
    }
}

/** Grows the touch area to at least [size] x [size] without growing what is drawn inside it. */
private fun Modifier.minimumTouchTarget(size: Dp = Dimens.Touch): Modifier = this.layout { measurable, constraints ->
    val placeable = measurable.measure(constraints)
    val minPx = size.roundToPx()
    val w = max(placeable.width, minPx).coerceIn(constraints.minWidth, constraints.maxWidth)
    val h = max(placeable.height, minPx).coerceIn(constraints.minHeight, constraints.maxHeight)
    layout(w, h) { placeable.place((w - placeable.width) / 2, (h - placeable.height) / 2) }
}

/** A 44 dp circular icon button: [icon] is drawn at [iconSize] in the middle of the touch target. */
@Composable
fun IconTap(
    icon: ImageVector,
    description: String,
    tint: Color,
    modifier: Modifier = Modifier,
    iconSize: Dp = Dimens.IconL,
    enabled: Boolean = true,
    stateDescription: String? = null,
    onClick: () -> Unit,
) {
    Box(
        modifier
            .size(Dimens.Touch)
            .clip(AppRadii.icon)
            .pressable(enabled = enabled, pressedScale = 0.9f, onClick = onClick)
            .then(if (stateDescription != null) Modifier.semantics { this.stateDescription = stateDescription } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, description, tint = tint, modifier = Modifier.size(iconSize))
    }
}

/**
 * Material 3 pill button: filled primary for [primary], error container for [danger], or outlined
 * tonal surface for standard actions. [outlined] keeps a [danger] action in the outlined style with
 * error-coloured content, for a destructive action that sits among outlined secondary buttons.
 */
@Composable
fun AppButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    primary: Boolean = false,
    danger: Boolean = false,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    outlined: Boolean = false,
) {
    val shape = AppRadii.control
    val filledDanger = danger && !outlined
    val fg = when {
        !enabled -> AppColors.TextMute
        primary -> AppColors.OnPrimary
        filledDanger -> AppColors.OnErrorContainer
        danger -> AppColors.Error
        else -> AppColors.Text
    }
    val bg = when {
        primary && enabled -> AppColors.Primary
        primary && !enabled -> AppColors.Card
        filledDanger && enabled -> AppColors.ErrorContainer
        else -> AppColors.Surface
    }
    val borderColor = when {
        primary && enabled -> Color.Transparent
        filledDanger && enabled -> Color.Transparent
        !enabled -> AppColors.LineSoft
        else -> AppColors.Line
    }
    Row(
        modifier
            .heightIn(min = Dimens.Touch)
            .clip(shape)
            .background(bg, shape)
            .then(if (borderColor.alpha > 0f) Modifier.border(BorderStroke(Dimens.Stroke, borderColor), shape) else Modifier)
            .pressable(enabled = enabled, onClick = onClick)
            .padding(horizontal = Dimens.RowGap, vertical = Dimens.RowPadV),
        horizontalArrangement = Arrangement.spacedBy(Space.S, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, null, tint = fg, modifier = Modifier.size(Dimens.IconS))
        Text(
            label,
            color = fg,
            style = AppType.Button,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private const val PlayPausePressedScale = 0.92f

/** Circular Material 3 primary play/pause button with subtle press scale. */
@Composable
fun PlayPauseButton(
    playing: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = Dimens.Touch,
) {
    val source = remember { MutableInteractionSource() }
    val base = modifier
        .size(size)
        .pressScale(source, pressedScale = PlayPausePressedScale)
        .clip(CircleShape)
        .background(AppColors.Primary, CircleShape)
        .clickable(
            interactionSource = source,
            indication = LocalIndication.current,
            role = Role.Button,
            onClick = onClick,
        )
    Box(base, contentAlignment = Alignment.Center) {
        Icon(
            if (playing) AppIcons.Pause else AppIcons.Play,
            contentDescription = if (playing) "Pause" else "Play",
            tint = AppColors.OnPrimary,
            modifier = Modifier.size(size * 0.44f),
        )
    }
}

/** Pill badge shown when audio is routed bit-perfect to a USB DAC. */
@Composable
fun BitPerfectBadge(modifier: Modifier = Modifier) {
    val shape = AppRadii.tag
    Text(
        "Bit-perfect",
        modifier = modifier
            .clip(shape)
            .background(AppColors.Positive.withAlpha(Alpha.Wash), shape)
            .border(BorderStroke(Dimens.Stroke, AppColors.Positive.withAlpha(Alpha.Border)), shape)
            .padding(horizontal = Space.S, vertical = Space.Hair),
        color = AppColors.Positive,
        style = AppType.Badge,
        maxLines = 1,
    )
}

/** Pill showing the track's audio format (e.g. `FLAC · 24-bit · 96 kHz`). */
@Composable
fun QualityPill(label: String, modifier: Modifier = Modifier) {
    val shape = AppRadii.tag
    Text(
        label,
        modifier = modifier
            .clip(shape)
            .background(AppColors.Surface.withAlpha(Alpha.TextOnArt), shape)
            .border(BorderStroke(Dimens.Stroke, AppColors.Line), shape)
            .padding(horizontal = Space.M, vertical = Space.Xs),
        color = AppColors.TextDim,
        style = AppType.Badge,
        maxLines = 1,
    )
}

/** Material 3 section header label. */
@Composable
fun SectionTitle(text: String, modifier: Modifier = Modifier, color: Color = AppColors.Primary) {
    Text(
        text,
        modifier = modifier,
        color = color,
        style = AppType.Section,
    )
}

/** Subtle hairline horizontal divider using the active theme's soft outline token. */
@Composable
fun AppDivider(modifier: Modifier = Modifier) {
    HorizontalDivider(modifier = modifier, thickness = Dimens.Stroke, color = AppColors.LineSoft)
}
