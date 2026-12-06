package dev.okarin.rustygrade.ui.screens

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.okarin.rustygrade.ui.components.AppButton
import dev.okarin.rustygrade.ui.components.Cover
import dev.okarin.rustygrade.ui.components.QualityPill
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.LocalAccent
import dev.okarin.rustygrade.ui.theme.LocalGlow
import dev.okarin.rustygrade.ui.theme.LocalMotionEnabled
import dev.okarin.rustygrade.ui.theme.Motion
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.motionTween
import dev.okarin.rustygrade.ui.theme.rememberReadableAccentOn
import dev.okarin.rustygrade.ui.theme.withAlpha
import java.io.File
import uniffi.rustygrade_ffi.ArtistLinkInfo

/** Result of an async detail load: [value] is null when the item does not exist. */
internal class DetailLoad<T>(val value: T?)

/** Play and Shuffle buttons shared by the album, artist and playlist headers. */
@Composable
internal fun DetailActionButtons(
    onPlay: () -> Unit,
    onShuffle: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    playLabel: String = "Play",
) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = Space.Gutter),
        horizontalArrangement = Arrangement.spacedBy(Dimens.RowPadV),
    ) {
        AppButton(
            playLabel, onPlay,
            modifier = Modifier.weight(1f).heightIn(min = Dimens.Touch),
            primary = true, icon = AppIcons.Play, enabled = enabled,
        )
        AppButton(
            "Shuffle", onShuffle,
            modifier = Modifier.weight(1f).heightIn(min = Dimens.Touch),
            icon = AppIcons.Shuffle, enabled = enabled,
        )
    }
}

/**
 * Hero block of a detail screen (album, artist, playlist): the cover blown up and blurred behind
 * everything, tinted by the cover glow and faded into the background; a large rounded cover; the
 * title (user metadata, sans), an optional artist-link row ([artistLinks] / [onArtistClick]) or
 * accent [subtitle] link, the meta line and the quality badge; then [actions] (Play / Shuffle).
 * [header] is the screen's back / menu row, drawn over the backdrop.
 *
 * Adapts to both Dark and Light color schemes: on light surfaces the blur and tint stay gentle so
 * dark text stays readable and the hero blends seamlessly into the track list below.
 *
 * [heroGlow] with [tintFromDetail] tints the backdrop from the opened detail's own cover instead of
 * the currently playing track (the artist page uses a neutral surface when it has no portrait).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DetailHero(
    coverPath: String?,
    title: String,
    meta: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    onSubtitle: (() -> Unit)? = null,
    artistLinks: List<ArtistLinkInfo> = emptyList(),
    onArtistClick: ((String) -> Unit)? = null,
    quality: String? = null,
    coverShape: Shape = AppRadii.cover,
    coverOverlay: @Composable BoxScope.() -> Unit = {},
    coverContent: (@Composable BoxScope.() -> Unit)? = null,
    heroGlow: Color? = null,
    tintFromDetail: Boolean = false,
    titleContent: (@Composable () -> Unit)? = null,
    header: @Composable () -> Unit,
    actions: @Composable () -> Unit,
) {
    val glow = if (tintFromDetail) (heroGlow ?: AppColors.Surface) else LocalGlow.current
    val bg = AppColors.Background
    val dark = AppColors.Dark
    val coverFile = remember(coverPath) { coverPath?.let(::File) }
    // Glow tint at the top, fading into the background so the track list reads on a flat ground.
    // On a light surface, keep the blur and tint gentle so dark text stays crisp.
    val topGlowAlpha = if (dark) Alpha.HeroFade else 0.16f
    val midBgAlpha = if (dark) Alpha.Muted else 0.72f
    val coverScrimAlpha = if (dark) Alpha.HeroScrim else 0.16f
    val tint = remember(glow, bg, topGlowAlpha, midBgAlpha) {
        Brush.verticalGradient(
            0f to glow.withAlpha(topGlowAlpha),
            0.45f to bg.withAlpha(midBgAlpha),
            1f to bg,
        )
    }
    val motion = LocalMotionEnabled.current
    // Saveable: the hero is a LazyColumn item, disposed when scrolled away; scrolling back must
    // not replay the entrance.
    var revealed by rememberSaveable { mutableStateOf(false) }
    val reveal = remember { Animatable(if (motion && !revealed) 0f else 1f) }
    LaunchedEffect(Unit) {
        reveal.animateTo(1f, motionTween(Motion.HeroRevealMs, motion))
        revealed = true
    }

    Box(modifier.fillMaxWidth()) {
        if (coverFile != null) {
            AsyncImage(
                coverFile,
                contentDescription = null,
                modifier = Modifier
                    .matchParentSize()
                    .blur(Dimens.BackdropBlur)
                    .graphicsLayer { alpha = coverScrimAlpha * reveal.value },
                contentScale = ContentScale.Crop,
            )
        }
        Box(Modifier.matchParentSize().background(tint))
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            header()
            Box(
                Modifier
                    .padding(top = Space.S)
                    .size(212.dp)
                    .graphicsLayer {
                        val p = reveal.value
                        alpha = p
                        val s = 0.94f + 0.06f * p
                        scaleX = s
                        scaleY = s
                    }
                    .clip(coverShape),
            ) {
                if (coverContent != null) {
                    coverContent()
                } else {
                    Cover(coverPath, Modifier.fillMaxSize(), bordered = false, shape = coverShape)
                }
                coverOverlay()
            }
            Spacer(Modifier.height(Space.L))
            if (titleContent != null) {
                titleContent()
            } else {
                Text(
                    title,
                    modifier = Modifier.padding(horizontal = Space.Xxl),
                    color = AppColors.Text,
                    style = AppType.HeroTitle,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (artistLinks.isNotEmpty() && onArtistClick != null) {
                ArtistLinkRow(artistLinks, onArtistClick, bg)
            } else if (subtitle != null) {
                Text(
                    subtitle,
                    modifier = Modifier
                        .heightIn(min = Dimens.Touch)
                        .clip(AppRadii.tag)
                        .then(if (onSubtitle != null) Modifier.clickable(role = Role.Button, onClick = onSubtitle) else Modifier)
                        .wrapContentHeight(Alignment.CenterVertically)
                        .padding(horizontal = Space.L, vertical = Space.Xs),
                    // Only a hero with a subtitle link reads the accent.
                    color = rememberReadableAccentOn(bg, LocalAccent.current),
                    style = AppType.RowTitle,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                meta,
                modifier = Modifier.padding(horizontal = Space.L),
                color = AppColors.TextDim,
                style = AppType.HeroMeta,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (quality != null) {
                Spacer(Modifier.height(Space.S))
                QualityPill(quality)
            }
            Spacer(Modifier.height(Space.L))
            actions()
            Spacer(Modifier.height(Space.M))
        }
    }
}

/**
 * Per-artist links of a multi-artist credit: a compact wrapped row of chips with a `+N` overflow
 * that expands the full list in place. A raw `"Alice; Bob"` string is never linked as one artist.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ArtistLinkRow(links: List<ArtistLinkInfo>, onClick: (String) -> Unit, bg: Color) {
    val visibleLimit = 3
    var expanded by remember(links) { mutableStateOf(false) }
    val shown = if (expanded) links else links.take(visibleLimit)
    val hidden = links.size - shown.size
    val shape = AppRadii.tag
    val tint = rememberReadableAccentOn(bg, LocalAccent.current)
    FlowRow(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = Space.L, vertical = Space.Xs),
        horizontalArrangement = Arrangement.spacedBy(Space.Compact, Alignment.CenterHorizontally),
        verticalArrangement = Arrangement.spacedBy(Space.Hair),
    ) {
        shown.forEach { link ->
            Text(
                link.name,
                modifier = Modifier
                    .heightIn(min = Dimens.Touch)
                    .clip(shape)
                    .pressable(pressedScale = 0.95f) { onClick(link.name) }
                    .padding(horizontal = Space.Compact, vertical = Space.Xs)
                    .wrapContentHeight(Alignment.CenterVertically),
                color = tint,
                style = AppType.RowMeta,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (hidden > 0) {
            val overflowLabel = if (hidden == 1) "1 more artist" else "$hidden more artists"
            Text(
                "+$hidden",
                modifier = Modifier
                    .heightIn(min = Dimens.Touch)
                    .clip(shape)
                    .semantics { contentDescription = overflowLabel }
                    .pressable(pressedScale = 0.95f) { expanded = true }
                    .padding(horizontal = Space.Compact, vertical = Space.Xs)
                    .wrapContentHeight(Alignment.CenterVertically),
                color = AppColors.TextDim,
                style = AppType.Badge,
                maxLines = 1,
            )
        }
    }
}
