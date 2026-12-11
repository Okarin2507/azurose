package dev.okarin.azurose.feature.nowplaying

import android.view.TextureView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.VideoSize
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import dev.okarin.azurose.online.ytm.Ytm
import dev.okarin.azurose.playback.PlaybackHub
import dev.okarin.azurose.playback.YtmDataSource
import dev.okarin.azurose.ui.theme.Space
import kotlin.math.abs
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import uniffi.azurose_ffi.YtmTrackInfo

/** Drift between song and video tolerated before the video is moved back in line. */
private const val MAX_DRIFT_MS = 400L
private const val SYNC_EVERY_MS = 500L

/**
 * Maps a song position onto its music video by relative progress (music videos often run longer
 * than the song), clamped inside the video; desktop `ytm_video::map_position`.
 */
internal fun mapPosition(posMs: Long, songMs: Long, videoMs: Long): Long {
    val pos = posMs.coerceAtLeast(0)
    if (videoMs <= 0) return pos
    val last = (videoMs - 1000).coerceAtLeast(0)
    return if (songMs > 0) (pos.toDouble() * videoMs / songMs).toLong().coerceIn(0, last) else pos.coerceAtMost(last)
}

/**
 * The official music video of [track], muted and kept in step with the song, which keeps playing
 * (its audio, queue position, stats and listening history stay on the song). The video player
 * lives only while this view is shown.
 */
@androidx.annotation.OptIn(UnstableApi::class)
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun YtmVideoView(track: YtmTrackInfo, maxHeight: Int, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val lookup by produceState<VideoLookup>(VideoLookup.Searching, track.videoId) {
        value = VideoLookup.Searching
        val id = try {
            Ytm.repository.musicVideoId(track)
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            null
        }
        value = id?.let { VideoLookup.Found(it) } ?: VideoLookup.None
    }
    val player = remember {
        ExoPlayer.Builder(context)
            .setMediaSourceFactory(DefaultMediaSourceFactory(YtmDataSource.Factory { Ytm.quality }))
            .build()
            .apply {
                volume = 0f
                trackSelectionParameters = trackSelectionParameters.buildUpon()
                    .setTrackTypeDisabled(C.TRACK_TYPE_AUDIO, true)
                    .build()
            }
    }
    var aspect by remember { mutableFloatStateOf(16f / 9f) }
    var ready by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    DisposableEffect(player) {
        val listener = object : Player.Listener {
            override fun onVideoSizeChanged(videoSize: VideoSize) {
                if (videoSize.width > 0 && videoSize.height > 0) {
                    aspect = videoSize.width * videoSize.pixelWidthHeightRatio / videoSize.height
                }
            }

            override fun onRenderedFirstFrame() {
                ready = true
            }

            override fun onPlayerError(error: PlaybackException) {
                failed = true
            }
        }
        player.addListener(listener)
        onDispose {
            player.removeListener(listener)
            player.release()
        }
    }
    val found = lookup as? VideoLookup.Found
    LaunchedEffect(found?.videoId, maxHeight) {
        if (found == null) return@LaunchedEffect
        ready = false
        failed = false
        player.setMediaItem(MediaItem.fromUri(YtmDataSource.videoUri(found.videoId, maxHeight)))
        player.prepare()
    }
    // Follow the song: play / pause with it and re-seek when the two drift apart.
    LaunchedEffect(found?.videoId) {
        if (found == null) return@LaunchedEffect
        while (true) {
            val playing = PlaybackHub.isPlaying.value
            val videoMs = player.duration.takeIf { it != C.TIME_UNSET } ?: 0L
            val target = mapPosition(PlaybackHub.estimatedPositionMs(), PlaybackHub.durationMs.value, videoMs)
            if (player.playbackState != Player.STATE_IDLE && abs(player.currentPosition - target) > MAX_DRIFT_MS) {
                player.seekTo(target)
            }
            player.playWhenReady = playing
            delay(SYNC_EVERY_MS)
        }
    }

    Box(modifier.fillMaxSize().background(Color.Black), contentAlignment = Alignment.Center) {
        if (found != null && !failed) {
            AndroidView(
                factory = { ctx -> TextureView(ctx).also(player::setVideoTextureView) },
                modifier = Modifier.aspectRatio(aspect),
                onRelease = { player.clearVideoTextureView(it) },
            )
        }
        when {
            lookup == VideoLookup.Searching || (found != null && !ready && !failed) -> LoadingIndicator()
            lookup == VideoLookup.None || failed -> Text(
                if (failed) "The music video cannot be played right now." else "No music video for this song.",
                color = Color.White,
                style = MaterialTheme.typography.bodyMedium,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(Space.Xxl),
            )
        }
    }
}

private sealed interface VideoLookup {
    data object Searching : VideoLookup
    data object None : VideoLookup
    data class Found(val videoId: String) : VideoLookup
}
