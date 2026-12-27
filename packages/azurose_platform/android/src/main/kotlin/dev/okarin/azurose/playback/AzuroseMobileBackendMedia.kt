package dev.okarin.azurose.playback

import android.content.Context
import android.net.Uri
import android.os.PowerManager
import androidx.media3.common.MediaItem as Media3MediaItem
import java.io.File
import uniffi.azurose_bridge.MediaItemU
import uniffi.azurose_bridge.MediaSourceU
import uniffi.azurose_bridge.TrackDetailU

// MediaItem builders, current-window reload, and power-state diagnostics extracted from
// AzuroseMobileBackend (CLN-20). Every method keeps the exact threading contract documented on
// AzuroseMobileBackend.

/**
 * Builds the Media3 item for [item], preserving the stream URLs from the engine instead of
 * the metadata-only `playUri` for network tracks. `StreamWithVideo` carries both adaptive
 * URLs in its tag so [PlaybackMediaSources] builds the merged video+audio source.
 */
internal fun AzuroseMobileBackend.mediaItemFor(
    item: MediaItemU,
    detail: TrackDetailU?,
): Media3MediaItem {
    val base = detail?.toMediaItem() ?: bareMediaItem(item)
    return when (val source = item.source) {
        is MediaSourceU.Stream -> base.buildUpon()
            .setUri(Uri.parse(source.url))
            .setTag(null)
            .build()
        is MediaSourceU.StreamWithVideo -> {
            val parts = videoStreamParts(source.videoUrl, source.audioUrl)
            val tag = VideoStreamTag(parts).takeIf { parts.isNotEmpty() }
            val primary = parts.firstOrNull()
            if (primary != null) {
                base.buildUpon().setUri(Uri.parse(primary)).setTag(tag).build()
            } else {
                base.buildUpon().setTag(tag).build()
            }
        }
        else -> base
    }
}

private fun AzuroseMobileBackend.bareMediaItem(item: MediaItemU): Media3MediaItem {
    val uri = when (val source = item.source) {
        is MediaSourceU.LocalFile -> Uri.fromFile(File(source.path))
        is MediaSourceU.Stream -> Uri.parse(source.url)
        is MediaSourceU.StreamWithVideo -> Uri.parse(source.audioUrl)
        is MediaSourceU.Uri -> Uri.parse(source.uri)
    }
    val builder = Media3MediaItem.Builder().setMediaId(item.key).setUri(uri)
    BackendPolicies.fallbackMediaMetadata(item.key, cachedSnapshot)?.let(builder::setMediaMetadata)
    return builder.build()
}

internal fun AzuroseMobileBackend.reloadCurrentImpl() {
    fadeAborted = true
    pendingAbortReason = "reload"
    main.post {
        if (released) return@post
        if (fadeActiveMain) {
            abandonFadeOnMain("reload")
        } else {
            pendingAbortReason = null
        }
        val exo = handle.exo
        if (exo.mediaItemCount == 0) return@post
        val items = List(exo.mediaItemCount) { exo.getMediaItemAt(it) }
        val index = exo.currentMediaItemIndex.coerceIn(0, items.lastIndex)
        val position = exo.currentPosition.coerceAtLeast(0L)
        val wasPlaying = exo.playWhenReady
        fileLoadedKey = null
        exo.setMediaSources(mediaSources.sourcesFor(items), index, position)
        exo.prepare()
        exo.playWhenReady = wasPlaying
    }
}

internal fun AzuroseMobileBackend.describePowerState(): String {
    val pm = appContext.getSystemService(Context.POWER_SERVICE) as? PowerManager
    val screen = if (pm?.isInteractive == true) "screen=on" else "screen=off"
    val saver = if (pm?.isPowerSaveMode == true) "saver=on" else "saver=off"
    return "$screen $saver"
}
