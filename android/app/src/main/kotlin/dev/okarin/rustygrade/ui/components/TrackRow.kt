package dev.okarin.rustygrade.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.okarin.rustygrade.ui.icons.OrbitIcons
import dev.okarin.rustygrade.ui.motion.PulseDot
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.LocalAccent
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.rememberReadableAccentOn
import dev.okarin.rustygrade.ui.theme.withAlpha
import uniffi.rustygrade_ffi.TrackInfo

/**
 * One track in a list. The playing track is drawn in the accent color with an accent edge and a
 * pulsing dot in place of its [number] (track number or position). Hearts show favorites.
 */
@Composable
fun TrackRow(
    track: TrackInfo,
    onClick: () -> Unit,
    onMore: () -> Unit,
    modifier: Modifier = Modifier,
    number: String? = null,
    showCover: Boolean = false,
) {
    val isCurrent = LocalNowPlayingId.current == track.id
    val isMaterial = Orbit.IsMaterial
    val bgColor = Orbit.Void
    // Only the playing row reads the accent, so an accent fade recomposes one row, not the list.
    val accent = when {
        !isCurrent -> Orbit.Text
        isMaterial -> Orbit.OnActiveContainer
        else -> rememberReadableAccentOn(bgColor, LocalAccent.current)
    }
    val metaColor = if (isCurrent && isMaterial) Orbit.OnActiveContainer.withAlpha(0.82f) else Orbit.TextDim
    // Membership is derived: liking one track recomposes only the row whose heart actually flips.
    val likedIds = LocalLikedIds.current
    val isLiked by remember(track.id, likedIds) { derivedStateOf { track.id in likedIds.value } }
    val subtitle = remember(track.artist, track.qualityLabel) {
        listOf(track.artist, track.qualityLabel).filter { it.isNotBlank() }.joinToString(" · ")
    }
    val duration = remember(track.durationSecs) { formatDuration(track.durationSecs) }
    Column(modifier.fillMaxWidth()) {
        Box(
            Modifier
                .fillMaxWidth()
                .then(
                    if (isMaterial && isCurrent) {
                        Modifier.padding(horizontal = Space.S, vertical = Space.Hair).clip(Orbit.Shapes.row).background(Orbit.ActiveContainer)
                    } else {
                        Modifier
                    },
                ),
        ) {
            if (isCurrent && !isMaterial) {
                // A faint accent wash fading out to the right, under an accent edge.
                val wash = remember(accent, bgColor) {
                    Brush.horizontalGradient(listOf(accent.withAlpha(Alpha.Wash), bgColor.withAlpha(0f)))
                }
                Box(Modifier.matchParentSize().background(wash))
                Box(Modifier.align(Alignment.CenterStart).width(Dimens.Rule).height(28.dp).background(accent))
            }
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(Orbit.Shapes.row)
                    .pressable(pressedScale = 0.985f, onClick = onClick)
                    .padding(
                        start = if (isMaterial && isCurrent) Space.S else Space.Gutter,
                        end = if (isMaterial && isCurrent) Space.Hair else Space.Xs,
                        top = Dimens.RowPadV,
                        bottom = Dimens.RowPadV,
                    ),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.M),
            ) {
                if (showCover) {
                    Cover(track.thumbPath, size = Dimens.RowCover)
                } else if (number != null) {
                    Box(
                        Modifier
                            .widthIn(min = Space.Xxl)
                            .then(if (isCurrent) Modifier.semantics { contentDescription = "Now playing, $number" } else Modifier),
                        contentAlignment = Alignment.CenterEnd,
                    ) {
                        if (isCurrent) {
                            PulseDot(accent, size = 5.dp, active = LocalIsPlaying.current)
                        } else {
                            Text(
                                number,
                                color = Orbit.TextDim,
                                style = OrbitType.Numeric,
                                textAlign = TextAlign.End,
                                maxLines = 1,
                            )
                        }
                    }
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                    Text(
                        track.title,
                        color = accent,
                        style = if (isCurrent) OrbitType.RowTitleActive else OrbitType.RowTitle,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        subtitle,
                        color = metaColor,
                        style = OrbitType.RowMeta,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (isLiked) Icon(OrbitIcons.Heartfilled, "Favorite", tint = Orbit.Danger, modifier = Modifier.size(Dimens.IconXs))
                Text(duration, color = metaColor, style = OrbitType.Numeric, maxLines = 1)
                Box(
                    Modifier.size(Dimens.Touch).clip(Orbit.Shapes.icon).clickable(onClick = onMore),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(OrbitIcons.More, "More", tint = metaColor, modifier = Modifier.size(Dimens.IconM))
                }
            }
        }
        Divider(Modifier.padding(horizontal = Space.Gutter))
    }
}
