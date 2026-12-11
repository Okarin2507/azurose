package dev.okarin.azurose.online.ytm

import java.io.IOException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runInterruptible
import uniffi.azurose_ffi.LyricsInfo
import uniffi.azurose_ffi.YtmArtistInfo
import uniffi.azurose_ffi.YtmCollectionInfo
import uniffi.azurose_ffi.YtmFeedInfo
import uniffi.azurose_ffi.YtmPlaylistCardInfo
import uniffi.azurose_ffi.YtmRadioInfo
import uniffi.azurose_ffi.YtmSearchFilterInfo
import uniffi.azurose_ffi.YtmSearchResultsInfo
import uniffi.azurose_ffi.YtmTrackInfo
import uniffi.azurose_ffi.YtmTrackPageInfo
import uniffi.azurose_ffi.ytmCollectionBrowseId
import uniffi.azurose_ffi.ytmParseArtist
import uniffi.azurose_ffi.ytmParseCollection
import uniffi.azurose_ffi.ytmParseFeed
import uniffi.azurose_ffi.ytmParseLibraryPlaylists
import uniffi.azurose_ffi.ytmParseLikedSongs
import uniffi.azurose_ffi.ytmParseNext
import uniffi.azurose_ffi.ytmParseSearch
import uniffi.azurose_ffi.ytmPickMusicVideo
import uniffi.azurose_ffi.ytmPlainLyricsDoc
import uniffi.azurose_ffi.ytmSearchParams
import uniffi.azurose_ffi.ytmTimedLyricsDoc
import uniffi.azurose_ffi.ytmVideoCounterpart
import uniffi.azurose_ffi.ytmVideoSearchParams

/** YouTube Music lyrics of one track: [timed] lines, or else [plain] text (either may be null). */
class YtmLyricsBundle(val timed: LyricsInfo?, val plain: LyricsInfo?)

/**
 * Suspending YouTube Music browse / search / lyrics calls for the UI and the playback layer.
 * Every call runs on the IO dispatcher; every failure (network, parsing, bad arguments) is surfaced as a
 * [YtmException] with a user-facing message; only coroutine cancellation passes through unchanged.
 */
class YtmRepository(private val auth: YtmAuthStore, private val client: InnertubeClient) {
    private suspend fun <T> io(block: () -> T): T = runInterruptible(Dispatchers.IO) {
        try {
            block()
        } catch (e: YtmException) {
            throw e
        } catch (e: CancellationException) {
            throw e
        } catch (e: InterruptedException) {
            throw e // runInterruptible turns this into a cancellation
        } catch (e: uniffi.azurose_ffi.YtmFfiException) {
            throw YtmException(YtmException.Kind.Malformed, "Unexpected answer from YouTube Music")
        } catch (e: IOException) {
            throw YtmException(YtmException.Kind.Offline, "YouTube Music is unreachable").apply { initCause(e) }
        } catch (e: Exception) {
            // Parser or JSON surprises: never let a raw exception reach callers that only catch YtmException.
            throw YtmException(YtmException.Kind.Malformed, "Unexpected answer from YouTube Music").apply { initCause(e) }
        }
    }

    val signedIn: Boolean get() = auth.current != null

    suspend fun home(continuation: String? = null): YtmFeedInfo = io {
        ytmParseFeed(continuation?.let { client.continuation("browse", it) } ?: client.browse("FEmusic_home"))
    }

    suspend fun explore(continuation: String? = null): YtmFeedInfo = io {
        ytmParseFeed(continuation?.let { client.continuation("browse", it) } ?: client.browse("FEmusic_explore"))
    }

    suspend fun search(query: String, filter: YtmSearchFilterInfo, continuation: String? = null): YtmSearchResultsInfo = io {
        val raw = continuation?.let { client.continuation("search", it) }
            ?: client.search(query.trim(), ytmSearchParams(filter))
        ytmParseSearch(raw, filter)
    }

    /** An album or playlist; pass [continuation] for the next page of tracks. */
    suspend fun collection(id: String, continuation: String? = null): YtmCollectionInfo = io {
        val browseId = ytmCollectionBrowseId(id)
        val raw = continuation?.let { client.continuation("browse", it) } ?: client.browse(browseId)
        val detail = ytmParseCollection(browseId, raw)
        if (continuation == null && detail.tracks.isEmpty()) {
            throw YtmException(YtmException.Kind.NotFound, "This playlist is empty, private or has no playable songs")
        }
        detail
    }

    suspend fun artist(browseId: String): YtmArtistInfo = io {
        if (!browseId.startsWith("UC")) throw YtmException(YtmException.Kind.NotFound, "Invalid artist id")
        ytmParseArtist(browseId, client.browse(browseId))
    }

    /** The radio (up next) for a track; the first item is usually the track itself. */
    suspend fun radio(videoId: String, playlistId: String? = null): YtmRadioInfo = io {
        ytmParseNext(client.next(videoId, playlistId))
    }

    suspend fun libraryPlaylists(): List<YtmPlaylistCardInfo> = io {
        ytmParseLibraryPlaylists(client.browse("FEmusic_library_landing"))
    }

    suspend fun likedSongs(continuation: String? = null): YtmTrackPageInfo = io {
        ytmParseLikedSongs(continuation?.let { client.continuation("browse", it) } ?: client.browse("FEmusic_liked_videos"))
    }

    /** One track's metadata by id (a pasted link). */
    suspend fun track(videoId: String): YtmTrackInfo? = io {
        ytmParseNext(client.next(videoId, null)).tracks.firstOrNull { it.videoId == videoId }
    }

    /**
     * The lyrics tab of a track, as on desktop (`fetch_lyrics_bundle_for_video`): timed lines from
     * the Android client, and plain text from the web client only when there are no timed lines.
     */
    suspend fun lyrics(videoId: String): YtmLyricsBundle = io {
        val lyricsId = ytmParseNext(client.next(videoId, null)).lyricsBrowseId ?: return@io YtmLyricsBundle(null, null)
        val timed = runCatching { ytmTimedLyricsDoc(client.timedLyrics(lyricsId)) }.getOrNull()
        val plain = if (timed == null) runCatching { ytmPlainLyricsDoc(client.browse(lyricsId)) }.getOrNull() else null
        YtmLyricsBundle(timed, plain)
    }

    /** The video id of [track]'s music video (its OMV counterpart, else a matching search hit). */
    suspend fun musicVideoId(track: YtmTrackInfo): String? = io {
        ytmVideoCounterpart(client.next(track.videoId, null, audioOnly = false), track.videoId)?.let { return@io it }
        if (track.title.isBlank()) return@io null
        val raw = client.search("${track.artist} ${track.title}".trim(), ytmVideoSearchParams())
        ytmPickMusicVideo(raw, track)
    }
}
