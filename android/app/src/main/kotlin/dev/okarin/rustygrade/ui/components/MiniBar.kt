package dev.okarin.rustygrade.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.media.PlaybackHub
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.LocalPowerSaveMode
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.LocalAccent
import dev.okarin.rustygrade.ui.theme.LocalMotionEnabled
import dev.okarin.rustygrade.ui.theme.Motion
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.motionTween
import kotlin.math.abs

/**
 * Persistent mini player above the bottom navigation: cover, title/artist, quick like, skip next,
 * circular play/pause button, and a thin progress line along the top edge. Tap or swipe up expands;
 * swipe left/right skips tracks.
 */
@Composable
fun MiniBar(onExpand: () -> Unit, modifier: Modifier = Modifier) {
    val env = LocalEnv.current
    val state by PlaybackHub.state.collectAsStateWithLifecycle()
    // The real state for the play/pause button; the shell's LocalIsPlaying (false while
    // backgrounded or covered by the player) only gates the decorative marquee.
    val isPlaying by PlaybackHub.isPlaying.collectAsStateWithLifecycle()
    val powerSave = LocalPowerSaveMode.current
    val motion = LocalMotionEnabled.current
    val marqueeActive = LocalIsPlaying.current && motion && !powerSave
    // Position/duration are read inside the draw lambda only: a tick redraws the 2 dp line, it does
    // not recompose the bar. Collection stops with the lifecycle, and the read is skipped while a
    // full-screen overlay covers the bar.
    val positionMs = PlaybackHub.positionMs.collectAsStateWithLifecycle()
    val durationMs = PlaybackHub.durationMs.collectAsStateWithLifecycle()
    val density = LocalDensity.current
    val threshold = with(density) { 64.dp.toPx() }
    val upThreshold = with(density) { 48.dp.toPx() }
    val maxNudgePx = with(density) { 28.dp.toPx() }
    val expand = rememberUpdatedState(onExpand)
    // Window position of the play button's centre: the full-screen player's blot grows from here.
    val playButtonCenter = remember { mutableStateOf<Offset?>(null) }
    var dragNudgeX by remember { mutableFloatStateOf(0f) }
    val animatedNudgeX by animateFloatAsState(
        targetValue = if (powerSave || !motion) 0f else dragNudgeX,
        animationSpec = motionTween(Motion.PressMs, motion),
        label = "minibar-nudge",
    )
    val track = state?.current ?: return
    val likedState = LocalLikedIds.current
    val liked by remember(track.id, likedState) { derivedStateOf { track.id in likedState.value } }
    val canNext = state?.canNext == true
    val lineSoft = AppColors.LineSoft
    val progressAccent = LocalAccent.current

    Box(
        modifier
            .fillMaxWidth()
            .background(AppColors.Surface)
            .drawBehind {
                val rule = Size(size.width, Dimens.Rule.toPx())
                drawRect(lineSoft, Offset.Zero, rule)
                if (env.nav.playerOpen) return@drawBehind
                val d = durationMs.value
                val f = if (d > 0) (positionMs.value.toFloat() / d).coerceIn(0f, 1f) else 0f
                if (f > 0f) {
                    drawRect(progressAccent, Offset.Zero, Size(size.width * f, rule.height))
                }
            }
            .semantics {
                // Swipe gestures have no TalkBack equivalent: expose them as actions.
                customActions = listOf(
                    CustomAccessibilityAction("Expand player") {
                        env.nav.playerOrigin = playButtonCenter.value
                        expand.value()
                        true
                    },
                    CustomAccessibilityAction("Next track") { env.playback.next(); true },
                    CustomAccessibilityAction("Previous track") { env.playback.previous(); true },
                )
            }
            .pointerInput(threshold, upThreshold, maxNudgePx) {
                var totalX = 0f
                var totalY = 0f
                detectDragGestures(
                    onDragStart = {
                        totalX = 0f
                        totalY = 0f
                        dragNudgeX = 0f
                    },
                    onDragCancel = {
                        totalX = 0f
                        totalY = 0f
                        dragNudgeX = 0f
                    },
                    onDragEnd = {
                        when {
                            abs(totalX) >= abs(totalY) && totalX <= -threshold -> env.playback.next()
                            abs(totalX) >= abs(totalY) && totalX >= threshold -> env.playback.previous()
                            totalY < -upThreshold && abs(totalY) > abs(totalX) -> {
                                env.nav.playerOrigin = playButtonCenter.value
                                expand.value()
                            }
                        }
                        totalX = 0f
                        totalY = 0f
                        dragNudgeX = 0f
                    },
                    onDrag = { change, amount ->
                        change.consume()
                        totalX += amount.x
                        totalY += amount.y
                        dragNudgeX = if (abs(totalX) >= abs(totalY)) {
                            (totalX * 0.25f).coerceIn(-maxNudgePx, maxNudgePx)
                        } else {
                            0f
                        }
                    },
                )
            }
            .pressable(pressedScale = 0.99f) {
                env.nav.playerOrigin = playButtonCenter.value
                expand.value()
            },
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .graphicsLayer { translationX = animatedNudgeX }
                .padding(start = Space.Gutter, end = Dimens.RowPadV, top = Dimens.RowPadV, bottom = Dimens.RowPadV),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.RowPadV),
        ) {
            Cover(track.thumbPath, size = Dimens.RowCover)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                // The marquee animation only runs while playing, visible and not in battery saver.
                Text(
                    track.title,
                    modifier = Modifier.fillMaxWidth().marqueeWhile(marqueeActive),
                    color = AppColors.Text,
                    style = AppType.RowTitle,
                    maxLines = 1,
                    softWrap = false,
                    overflow = if (marqueeActive) TextOverflow.Clip else TextOverflow.Ellipsis,
                )
                Text(
                    track.artist,
                    modifier = Modifier.fillMaxWidth().marqueeWhile(marqueeActive),
                    color = AppColors.TextDim,
                    style = AppType.RowMeta,
                    maxLines = 1,
                    softWrap = false,
                    overflow = if (marqueeActive) TextOverflow.Clip else TextOverflow.Ellipsis,
                )
            }
            Box(
                Modifier.size(Dimens.Touch).clip(AppRadii.icon).clickable(role = Role.Button) {
                    env.collections.setLiked(track.id, !liked)
                },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    if (liked) AppIcons.Favorite else AppIcons.FavoriteBorder,
                    if (liked) "Unlike" else "Like",
                    tint = if (liked) AppColors.Error else AppColors.TextDim,
                    modifier = Modifier.size(Dimens.IconMd),
                )
            }
            Box(
                Modifier.size(Dimens.Touch).clip(AppRadii.icon).clickable(enabled = canNext, role = Role.Button) { env.playback.next() },
                contentAlignment = Alignment.Center,
            ) {
                Icon(AppIcons.SkipNext, "Next track", tint = if (canNext) AppColors.Text else AppColors.TextMute, modifier = Modifier.size(Dimens.IconMd))
            }
            Box(
                Modifier.height(48.dp).onGloballyPositioned { coords ->
                    playButtonCenter.value = coords.positionInWindow() + Offset(coords.size.width / 2f, coords.size.height / 2f)
                },
                contentAlignment = Alignment.Center,
            ) {
                PlayPauseButton(playing = isPlaying, onClick = { env.playback.togglePlay() }, size = Dimens.Touch)
            }
        }
    }
}

private fun Modifier.marqueeWhile(enabled: Boolean): Modifier =
    if (enabled) basicMarquee(iterations = Int.MAX_VALUE) else this
