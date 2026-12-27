package dev.okarin.azurose.playback

import android.content.Context
import android.net.Uri
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import java.io.File
import uniffi.azurose_bridge.AlbumDetailU
import uniffi.azurose_bridge.AlbumSummaryU
import uniffi.azurose_bridge.TrackDetailU

/**
 * Cover files as `content://` URIs another process can load (`file://` inside the private app
 * directory is unreadable for Android Auto and the system media UI).
 */
object ArtworkUris {
    // Plain values only: holding a Context in a static field leaks it. Written once at startup on
    // the main thread, read from any thread.
    @Volatile
    private var coversDir: File? = null

    @Volatile
    private var ytmArtDir: File? = null

    @Volatile
    private var authority: String? = null

    fun init(app: Context) {
        val appContext = app.applicationContext
        coversDir = runCatching { File(appContext.filesDir, CoverProvider.COVERS_DIR).canonicalFile }.getOrNull()
        ytmArtDir = runCatching { File(appContext.filesDir, CoverProvider.YTM_ART_DIR).canonicalFile }.getOrNull()
        authority = CoverProvider.authority(appContext.packageName)
    }

    fun of(path: String?): Uri? {
        if (path == null) return null
        val file = File(path)
        val covers = coversDir
        val ytmArt = ytmArtDir
        val authority = authority
        if (authority == null || (covers == null && ytmArt == null)) return Uri.fromFile(file)
        // Only plain files directly in the cover / YTM-art caches are served; anything else stays a file URI.
        // Fast-path exact parent path match to avoid a synchronous realpath() syscall on the main thread.
        val parentFile = file.parentFile ?: return Uri.fromFile(file)
        val rawParent = parentFile.path
        val parent = if (!rawParent.contains("..") &&
            ((covers != null && rawParent == covers.path) ||
                (ytmArt != null && rawParent == ytmArt.path))
        ) {
            parentFile
        } else {
            runCatching { parentFile.canonicalFile }.getOrNull()
        }
        return when {
            covers != null && parent == covers ->
                Uri.Builder().scheme("content").authority(authority).appendPath(file.name).build()
            ytmArt != null && parent == ytmArt ->
                Uri.Builder().scheme("content").authority(authority)
                    .appendPath(CoverProvider.YTM_ART_DIR)
                    .appendPath(file.name)
                    .build()
            else -> Uri.fromFile(file)
        }
    }
}


/**
 * WP10.4: the stream URLs behind one `StreamWithVideo` item. YouTube Music adaptive formats
 * deliver video-only and audio-only streams separately; a muxed/identical URL is one stream.
 * Pure so the merge plan is JVM-testable.
 */
internal fun videoStreamParts(videoUrl: String, audioUrl: String): List<String> {
    val video = videoUrl.trim()
    val audio = audioUrl.trim()
    return when {
        video.isEmpty() && audio.isEmpty() -> emptyList()
        video.isEmpty() -> listOf(audio)
        audio.isEmpty() || video == audio -> listOf(video)
        else -> listOf(video, audio)
    }
}

/** Tag carried on a Media3 `MediaItem` through `setMediaSources`/`swapHandle`/`reloadCurrent`. */
internal data class VideoStreamTag(val parts: List<String>)

/**
 * `mediaId` is the track identity (`TrackDetailU.key` — the absolute path, or the SAF
 * logical id): that is what the engine's queue matches when the backend moves on by itself.
 * The playable URI is `file://` or the SAF `content://` (`playUri`). YouTube Music artwork
 * URLs from the legacy DTO are gone with the parked YTM surface (P10); a stream detail
 * carries no thumbnail and simply gets no artwork here.
 */
fun TrackDetailU.toMediaItem(): MediaItem = MediaItem.Builder()
    .setMediaId(key)
    .setUri(playUri)
    .setMediaMetadata(
        MediaMetadata.Builder()
            .setTitle(title)
            .setArtist(artist)
            .setAlbumTitle(album)
            .setTrackNumber(trackNumber.takeIf { it > 0 })
            .setDiscNumber(discNumber)
            .setDurationMs((durationS * 1000).toLong())
            .setArtworkUri(ArtworkUris.of(thumbPath))
            .setIsPlayable(true)
            .setIsBrowsable(false)
            .build(),
    )
    .build()

/** Browse-tree ids for Android Auto and other controllers. */
object BrowseIds {
    const val ROOT = "root"
    private const val ALBUM = "album:"
    private const val TRACK = "track:"

    fun album(key: String) = ALBUM + key
    fun track(albumKey: String, index: Int) = "$TRACK$index:$albumKey"

    fun albumKey(mediaId: String): String? = mediaId.takeIf { it.startsWith(ALBUM) }?.removePrefix(ALBUM)

    /** `track:<index>:<album key>` -> (album key, index). */
    fun trackRef(mediaId: String): Pair<String, Int>? {
        if (!mediaId.startsWith(TRACK)) return null
        val rest = mediaId.removePrefix(TRACK)
        val sep = rest.indexOf(':')
        if (sep <= 0) return null
        val index = rest.substring(0, sep).toIntOrNull() ?: return null
        return rest.substring(sep + 1) to index
    }
}

fun AlbumSummaryU.toBrowseItem(): MediaItem = MediaItem.Builder()
    .setMediaId(BrowseIds.album(key))
    .setMediaMetadata(
        MediaMetadata.Builder()
            .setTitle(name)
            .setArtist(artist)
            .setArtworkUri(ArtworkUris.of(thumbPath))
            .setIsBrowsable(true)
            .setIsPlayable(false)
            .setMediaType(MediaMetadata.MEDIA_TYPE_ALBUM)
            .build(),
    )
    .build()

fun TrackDetailU.toBrowseItem(albumKey: String, index: Int): MediaItem =
    toMediaItem().buildUpon().setMediaId(BrowseIds.track(albumKey, index)).build()

/** The browse item for an album known only by its detail (name/artist parsed from the key). */
fun AlbumDetailU.toBrowseItem(): MediaItem = MediaItem.Builder()
    .setMediaId(BrowseIds.album(key))
    .setMediaMetadata(
        MediaMetadata.Builder()
            .setTitle(name)
            .setArtist(artist)
            .setArtworkUri(ArtworkUris.of(thumbPath))
            .setIsBrowsable(true)
            .setIsPlayable(false)
            .setMediaType(MediaMetadata.MEDIA_TYPE_ALBUM)
            .build(),
    )
    .build()

/** Start index of browse [page] (overflow-safe: controllers often pass `Int.MAX_VALUE` sizes). */
internal fun pageStartIndex(page: Int, pageSize: Int, size: Int): Int {
    if (page < 0 || pageSize <= 0) return 0
    return (page.toLong() * pageSize.toLong()).coerceIn(0L, size.toLong()).toInt()
}

/**
 * The `[previous?, current, next?]` window around [start] in [items], with the start index
 * rebased into the window. This is the timeline a controller-initiated `setMediaItems` may
 * hand the session player (WP6.3): ExoPlayer never needs the whole list — the engine owns
 * the queue and the backend window follows it — and a previous item keeps the session's
 * Previous verb meaningful.
 */
internal fun <T> windowAround(items: List<T>, start: Int): Pair<List<T>, Int> {
    if (items.isEmpty() || start !in items.indices) return items to 0
    val from = if (start > 0) start - 1 else start
    val to = minOf(items.size, start + 2)
    return items.subList(from, to) to (start - from)
}

/** One browse page sliced from [items] (album children; the root pages in Rust instead). */
internal fun <T> pagedSlice(items: List<T>, page: Int, pageSize: Int): List<T> {
    if (page < 0 || pageSize <= 0) return emptyList()
    val from = pageStartIndex(page, pageSize, items.size)
    val to = (from.toLong() + pageSize.toLong()).coerceIn(from.toLong(), items.size.toLong()).toInt()
    return items.subList(from, to)
}
