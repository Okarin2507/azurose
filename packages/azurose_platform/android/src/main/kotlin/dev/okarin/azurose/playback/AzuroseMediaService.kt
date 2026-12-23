package dev.okarin.azurose.playback

import android.app.PendingIntent
import android.content.Intent
import android.os.Bundle
import android.util.Log
import androidx.annotation.OptIn
import androidx.core.content.ContextCompat
import androidx.media3.common.MediaItem
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionError
import androidx.media3.session.SessionResult
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.MoreExecutors
import dev.okarin.azurose.data.library.ContentResolverOpener
import dev.okarin.azurose.data.library.LibraryFeedRefresher
import dev.okarin.azurose.platform.R
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.TimeUnit
import uniffi.azurose_bridge.EngineCommandU
import uniffi.azurose_bridge.QueueScopeU
import uniffi.azurose_bridge.QueueSectionU
import uniffi.azurose_bridge.albumDetail
import uniffi.azurose_bridge.albumsPage
import uniffi.azurose_bridge.engineEvents
import uniffi.azurose_bridge.engineInit
import uniffi.azurose_bridge.engineInstanceId
import uniffi.azurose_bridge.engineRegisterUriOpener
import uniffi.azurose_bridge.enginePlayAlbum
import uniffi.azurose_bridge.enginePlayTracks
import uniffi.azurose_bridge.engineSend
import uniffi.azurose_bridge.engineAddToQueue
import uniffi.azurose_bridge.engineClearQueue
import uniffi.azurose_bridge.engineInsertPlayNext
import uniffi.azurose_bridge.engineJumpToQueue
import uniffi.azurose_bridge.engineMoveInQueue
import uniffi.azurose_bridge.engineRemoveFromQueue
import uniffi.azurose_bridge.loadSettings
import uniffi.azurose_bridge.trackById

/**
 * Foreground media service: ExoPlayer + the Rust engine behind a `MediaLibrarySession`.
 * The session gives the lockscreen, notification, Bluetooth (AVRCP) and Android Auto their
 * controls.
 *
 * WP6.2 topology: this service owns no queue logic. Standard transport reaches the engine
 * through [AzurosePlayer]'s hooks, custom session commands and the browse tree call the
 * Rust engine directly via uniffi (never through Dart — the service must work with no
 * Flutter engine alive), and the service itself calls `engine_init` when started without
 * the UI. The queue/window/crossfade reconciliation the legacy `PlaybackCoordinator` did
 * in Kotlin is WP6.3's engine work.
 */
@OptIn(UnstableApi::class)
class AzuroseMediaService : MediaLibraryService() {
    private var session: MediaLibrarySession? = null
    private var sessionPlayer: AzurosePlayer? = null
    private lateinit var backend: AzuroseMobileBackend
    private val io = MoreExecutors.listeningDecorator(Executors.newSingleThreadExecutor())
    // WP6.4 review fix 6: the SAF/MediaStore gather must not queue behind session
    // commands on [io] (single thread) — cold-start play/browse would wait out the walk.
    private val feedIo = Executors.newSingleThreadExecutor { r ->
        Thread(r, "azurose-library-feed").apply { isDaemon = true }
    }

    override fun onCreate() {
        super.onCreate()
        ArtworkUris.init(this)
        // Status-bar icon: the white Azurose glyph instead of Media3's generic note.
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider.Builder(this).build().apply {
                setSmallIcon(R.drawable.ic_notification)
            },
        )

        backend = AzuroseMobileBackend.getOrCreate(this)
        val player = AzurosePlayer(backend.currentPlayer(), backend)
        sessionPlayer = player
        backend.onPlayerSwapped = { sessionPlayer?.swapPlayer(it) }
        backend.onMediaServiceAttached(true)

        val launch = packageManager.getLaunchIntentForPackage(packageName)
            ?: Intent().setClassName(
                packageName,
                "io.flutter.embedding.android.FlutterActivity",
            )
        val openApp = PendingIntent.getActivity(
            this, 0, launch,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val mediaSession = MediaLibrarySession.Builder(this, player, LibraryCallback())
            .setId("azurose")
            .setSessionActivity(openApp)
            .build()
        session = mediaSession
        // Flutter drives the Rust engine directly over FRB rather than binding a
        // MediaController to this service. Register the session explicitly so
        // MediaSessionService attaches MediaNotificationManager (foreground service,
        // MediaStyle notification, lockscreen/Dynamic Island) and its session listener.
        addSession(mediaSession)

        // The service starts the engine itself when the UI never did (notification/boot/
        // headset start). On the IO thread: engine_init builds the Rust runtime, then the
        // settings this side must apply (USB policy) and the snapshot sink follow. If Dart
        // already inited the engine (adopting the plugin-registered backend), every call
        // here is a no-op reuse of the one instance (log line proves the shared id).
        io.submit {
            try {
                // WP6.4: register the SAF/MediaStore opener BEFORE engine_init, so the
                // winning init adopts it (or it replaces the running engine's opener).
                runCatching { engineRegisterUriOpener(ContentResolverOpener(contentResolver)) }
                    .onFailure { Log.w(TAG, "engineRegisterUriOpener failed: ${it.message}") }
                val info = engineInit(filesDir.absolutePath, backend)
                Log.i(TAG, "engineInit: appDir=${info.appDir} backend=${info.backend} reused=${info.reused} id=${engineInstanceId()}")
                runCatching { backend.applySettings(loadSettings()) }
                    .onFailure { Log.w(TAG, "loadSettings failed: ${it.message}") }
                runCatching { engineEvents(backend) }
                    .onFailure { Log.w(TAG, "engineEvents failed: ${it.message}") }
                // WP6.4: push the library feed (no rescan triggered here: a service-only
                // start must not rescan under a live UI; the engine folds the feed into
                // its next scan, and the plugin's ensureEngine rescans after pushing).
                // On [feedIo], never [io]: the walk can take seconds and session
                // commands queue on io.
                feedIo.submit {
                    runCatching { LibraryFeedRefresher.pushIfNeeded(this@AzuroseMediaService) }
                        .onFailure { Log.w(TAG, "library feed push failed: ${it.message}") }
                }
            } catch (e: Exception) {
                Log.e(TAG, "engineInit failed; session commands will fail until Dart init", e)
            }
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession? = session

    override fun onTaskRemoved(rootIntent: Intent?) {
        // The engine persists its own session; nothing to save here. Keep playing in the
        // background; stop the service only when there is nothing loaded to hear.
        val snap = if (::backend.isInitialized) backend.snapshot() else null
        if (snap == null || snap.currentKey == null) stopSelf()
    }

    override fun onDestroy() {
        // Detach backend callbacks first so a destroyed service/player is never retained
        // and the backend knows to restart the service on the next playback start.
        if (::backend.isInitialized) {
            backend.onMediaServiceAttached(false)
            backend.onPlayerSwapped = null
            backend.onStateChanged = null
        }
        // The session goes first: no controller may reach the player while it is released.
        session?.run {
            if (isSessionAdded(this)) removeSession(this)
            release()
            session = null
        }
        sessionPlayer = null
        // The backend + engine are process-wide singletons (the plugin may bring the UI
        // back); destroying the service must not tear either down.
        io.shutdown()
        runCatching { io.awaitTermination(250, TimeUnit.MILLISECONDS) }
        feedIo.shutdown()
        runCatching { feedIo.awaitTermination(250, TimeUnit.MILLISECONDS) }
        super.onDestroy()
    }

    /** Maps a unified queue index (as controllers see it) to (section, in-section index). */
    private fun sectionOf(index: Int): Pair<QueueSectionU, Int> {
        val playNextLen = backend.snapshot()?.playNextLen?.toInt() ?: 0
        return if (index < playNextLen) {
            QueueSectionU.PLAY_NEXT to index
        } else {
            QueueSectionU.SOURCE to (index - playNextLen)
        }
    }

    private inner class LibraryCallback : MediaLibrarySession.Callback {
        /** The service is exported: only this app's own controllers may use the queue commands. */
        private fun isOwn(controller: MediaSession.ControllerInfo) = controller.packageName == packageName

        override fun onConnect(
            session: MediaSession,
            controller: MediaSession.ControllerInfo,
        ): MediaSession.ConnectionResult {
            // Android Auto, Bluetooth and the system UI get the standard commands, not our custom ones.
            val commands = MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS.buildUpon()
                .apply { if (isOwn(controller)) PlaybackCommands.all.forEach { add(it) } }
                .build()
            return MediaSession.ConnectionResult.accept(
                commands,
                MediaSession.ConnectionResult.DEFAULT_PLAYER_COMMANDS,
            )
        }

        override fun onCustomCommand(
            session: MediaSession,
            controller: MediaSession.ControllerInfo,
            customCommand: SessionCommand,
            args: Bundle,
        ): ListenableFuture<SessionResult> {
            if (!isOwn(controller)) {
                return Futures.immediateFuture(SessionResult(SessionError.ERROR_PERMISSION_DENIED))
            }
            val ids = args.getStringArrayList(PlaybackCommands.ARG_IDS).orEmpty()
            val hasIndex = args.containsKey(PlaybackCommands.ARG_INDEX)
            val optionalIndex = if (hasIndex) args.getInt(PlaybackCommands.ARG_INDEX) else null
            val index = optionalIndex ?: 0
            val to = args.getInt(PlaybackCommands.ARG_TO, index)
            // Indices become unsigned in Rust: a negative one would turn into a huge position.
            val badOptionalIndex = when (customCommand.customAction) {
                PlaybackCommands.PLAY_ALBUM, PlaybackCommands.PLAY_TRACKS ->
                    optionalIndex != null && optionalIndex < 0
                else -> false
            }
            val usesRequiredIndex = when (customCommand.customAction) {
                PlaybackCommands.REMOVE_AT, PlaybackCommands.JUMP_TO, PlaybackCommands.MOVE_ITEM -> true
                else -> false
            }
            if (badOptionalIndex || (usesRequiredIndex && (index < 0 || to < 0))) {
                return Futures.immediateFuture(SessionResult(SessionError.ERROR_BAD_VALUE))
            }
            // The play/queue-insert twins block on the engine (track resolution over
            // uniffi) and this callback runs on the main Looper: dispatch them to IO and
            // report the outcome through the returned future (review finding). The sync
            // channel-send commands below stay inline.
            val blockingAction = when (customCommand.customAction) {
                PlaybackCommands.PLAY_ALBUM,
                PlaybackCommands.PLAY_ALBUM_SHUFFLED,
                PlaybackCommands.PLAY_TRACKS,
                PlaybackCommands.PLAY_TRACKS_SHUFFLED,
                PlaybackCommands.PLAY_NEXT,
                PlaybackCommands.ENQUEUE -> customCommand.customAction
                else -> null
            }
            if (blockingAction != null) {
                return try {
                    io.submit(Callable<SessionResult> {
                        try {
                            when (blockingAction) {
                                PlaybackCommands.PLAY_ALBUM ->
                                    enginePlayAlbum(args.getString(PlaybackCommands.ARG_KEY).orEmpty(), optionalIndex?.toUInt(), null)
                                PlaybackCommands.PLAY_ALBUM_SHUFFLED ->
                                    enginePlayAlbum(args.getString(PlaybackCommands.ARG_KEY).orEmpty(), null, true)
                                PlaybackCommands.PLAY_TRACKS ->
                                    enginePlayTracks(ids, optionalIndex?.toUInt(), null)
                                PlaybackCommands.PLAY_TRACKS_SHUFFLED ->
                                    enginePlayTracks(ids, null, true)
                                PlaybackCommands.PLAY_NEXT -> engineInsertPlayNext(ids)
                                else -> engineAddToQueue(ids) // ENQUEUE
                            }
                            SessionResult(SessionResult.RESULT_SUCCESS)
                        } catch (e: Exception) {
                            Log.w(TAG, "custom command $blockingAction failed: ${e.message}")
                            SessionResult(SessionError.ERROR_UNKNOWN)
                        }
                    })
                } catch (_: RejectedExecutionException) {
                    Futures.immediateFuture(SessionResult(SessionError.ERROR_UNKNOWN))
                }
            }
            try {
                when (customCommand.customAction) {
                    // PLAY_ALBUM/PLAY_TRACKS/PLAY_NEXT/ENQUEUE (+shuffled) handled above on IO.
                    PlaybackCommands.REMOVE_AT -> {
                        val (section, i) = sectionOf(index)
                        engineRemoveFromQueue(section, i.toUInt())
                    }
                    PlaybackCommands.JUMP_TO -> {
                        val (section, i) = sectionOf(index)
                        engineJumpToQueue(section, i.toUInt())
                    }
                    PlaybackCommands.CLEAR_QUEUE -> engineClearQueue(QueueScopeU.ALL)
                    // The file was rewritten on disk: the backend re-prepares its window at
                    // the same position (backend-local; the engine queue does not move).
                    PlaybackCommands.RELOAD_CURRENT -> backend.reloadCurrent()
                    PlaybackCommands.MOVE_ITEM -> {
                        val (fromSection, fromIndex) = sectionOf(index)
                        val (toSection, toIndex) = sectionOf(to)
                        engineMoveInQueue(fromSection, fromIndex.toUInt(), toSection, toIndex.toUInt())
                    }
                    PlaybackCommands.CYCLE_REPEAT -> engineSend(EngineCommandU.CYCLE_REPEAT)
                    PlaybackCommands.REFRESH_FX -> {
                        io.submit {
                            runCatching { backend.applySettings(loadSettings()) }
                                .onFailure { Log.w(TAG, "REFRESH_FX loadSettings failed: ${it.message}") }
                        }
                    }
                    PlaybackCommands.SYNC_LIBRARY -> engineSend(EngineCommandU.RESCAN_LIBRARY)
                    PlaybackCommands.USB_REQUEST_PERMISSION -> backend.requestUsbPermission()
                    PlaybackCommands.SET_USB_VOLUME ->
                        backend.setUsbHardwareVolume(args.getFloat(PlaybackCommands.ARG_FLOAT, 0.5f))
                    else -> return Futures.immediateFuture(SessionResult(SessionError.ERROR_NOT_SUPPORTED))
                }
            } catch (e: Exception) {
                Log.w(TAG, "custom command ${customCommand.customAction} failed: ${e.message}")
                return Futures.immediateFuture(SessionResult(SessionError.ERROR_UNKNOWN))
            }
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }

        override fun onGetLibraryRoot(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<MediaItem>> {
            val root = MediaItem.Builder()
                .setMediaId(BrowseIds.ROOT)
                .setMediaMetadata(
                    androidx.media3.common.MediaMetadata.Builder()
                        .setTitle("Azurose")
                        .setIsBrowsable(true)
                        .setIsPlayable(false)
                        .build(),
                )
                .build()
            return Futures.immediateFuture(LibraryResult.ofItem(root, params))
        }

        override fun onGetChildren(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            parentId: String,
            page: Int,
            pageSize: Int,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> {
            if (page < 0 || pageSize <= 0) {
                return Futures.immediateFuture(LibraryResult.ofError(SessionError.ERROR_BAD_VALUE))
            }
            return browse { children(parentId, page, pageSize, params) }
        }

        private fun children(
            parentId: String,
            page: Int,
            pageSize: Int,
            params: LibraryParams?,
        ): LibraryResult<ImmutableList<MediaItem>> {
            // Paged in Rust now (the legacy service loaded the whole library then sliced):
            // Media3's page/pageSize map straight onto the engine offset/limit.
            val offset = (page.toLong() * pageSize.toLong())
                .coerceIn(0L, UInt.MAX_VALUE.toLong()).toUInt()
            val limit = pageSize.toUInt()
            val items: List<MediaItem> = when {
                parentId == BrowseIds.ROOT ->
                    albumsPage(sort = "added_desc", artistKey = null, offset = offset, limit = limit)
                        .items.map { it.toBrowseItem() }
                BrowseIds.albumKey(parentId) != null -> {
                    // Stored disc/track order (albumDetail), NOT a sorted page: browse
                    // indices must mean the same track here, in onGetItem and in
                    // onSetMediaItems expansion (review finding).
                    val key = BrowseIds.albumKey(parentId)!!
                    val tracks = albumDetail(key)?.tracks.orEmpty()
                    val start = pageStartIndex(page, pageSize, tracks.size)
                    pagedSlice(tracks, page, pageSize).mapIndexed { i, track ->
                        track.toBrowseItem(key, start + i)
                    }
                }
                else -> emptyList()
            }
            return LibraryResult.ofItemList(ImmutableList.copyOf(items), params)
        }

        /** Runs a browse query on the I/O thread; a failing engine call is an error result, not a crash. */
        private fun <T : Any> browse(block: () -> LibraryResult<T>): ListenableFuture<LibraryResult<T>> {
            if (io.isShutdown) return Futures.immediateFuture(LibraryResult.ofError(SessionError.ERROR_UNKNOWN))
            return try {
                io.submit<LibraryResult<T>> {
                    try {
                        block()
                    } catch (e: Exception) {
                        LibraryResult.ofError(SessionError.ERROR_UNKNOWN)
                    }
                }
            } catch (_: RejectedExecutionException) {
                Futures.immediateFuture(LibraryResult.ofError(SessionError.ERROR_UNKNOWN))
            }
        }

        override fun onGetItem(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            mediaId: String,
        ): ListenableFuture<LibraryResult<MediaItem>> = browse {
            BrowseIds.albumKey(mediaId)?.let { key ->
                albumDetail(key)?.let { return@browse LibraryResult.ofItem(it.toBrowseItem(), null) }
            }
            BrowseIds.trackRef(mediaId)?.let { (key, i) ->
                albumDetail(key)?.tracks?.getOrNull(i)?.let {
                    return@browse LibraryResult.ofItem(it.toBrowseItem(key, i), null)
                }
            }
            LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
        }

        override fun onSetMediaItems(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
            mediaItems: MutableList<MediaItem>,
            startIndex: Int,
            startPositionMs: Long,
        ): ListenableFuture<MediaSession.MediaItemsWithStartPosition> {
            // Only our own ids are playable: browse ids (`album:`/`track:`) expand through
            // the engine, and a bare track id must exist in the library. Anything else
            // (a file:// URI from another app) is refused — the queue lives in Rust.
            //
            // Resolving also starts the engine queue at the same track. The returned timeline
            // is only the `[previous?, current, next?]` window around it (WP6.3): the session
            // player must not hold the caller's whole list, because the backend window (and
            // the engine behind it) owns the queue — the two converge on the same item.
            if (io.isShutdown) {
                return Futures.immediateFailedFuture(UnsupportedOperationException("Unsupported media item"))
            }
            return try {
                io.submit<MediaSession.MediaItemsWithStartPosition> {
                    val resolved = mutableListOf<MediaItem>()
                    val keys = mutableListOf<String>()
                    var resolvedStart = 0
                    var startRecorded = false
                    fun recordStart() {
                        if (!startRecorded) {
                            resolvedStart = resolved.size
                            startRecorded = true
                        }
                    }
                    mediaItems.forEachIndexed { callerIndex, item ->
                        val atStart = callerIndex == startIndex.coerceIn(0, mediaItems.lastIndex.coerceAtLeast(0))
                        if (atStart) recordStart()
                        val id = item.mediaId
                        val albumKey = BrowseIds.albumKey(id)
                        val trackRef = BrowseIds.trackRef(id)
                        when {
                            albumKey != null -> albumDetail(albumKey)?.tracks?.forEach { track ->
                                resolved += track.toMediaItem()
                                keys += track.key
                            }
                            trackRef != null -> {
                                val (key, i) = trackRef
                                albumDetail(key)?.tracks?.getOrNull(i)?.let { track ->
                                    resolved += track.toMediaItem()
                                    keys += track.key
                                }
                            }
                            else -> trackById(id)?.let { track ->
                                resolved += track.toMediaItem()
                                keys += track.key
                            }
                        }
                    }
                    if (resolved.isEmpty()) {
                        throw UnsupportedOperationException("Unsupported media item")
                    }
                    if (!startRecorded) resolvedStart = 0
                    resolvedStart = resolvedStart.coerceIn(0, resolved.lastIndex)
                    runCatching {
                        enginePlayTracks(keys, resolvedStart.toUInt(), null)
                    }.onFailure { Log.w(TAG, "onSetMediaItems enginePlayTracks failed: ${it.message}") }
                    val (window, windowStart) = windowAround(resolved, resolvedStart)
                    MediaSession.MediaItemsWithStartPosition(window, windowStart, startPositionMs)
                }
            } catch (_: RejectedExecutionException) {
                Futures.immediateFailedFuture(UnsupportedOperationException("Unsupported media item"))
            }
        }

        /** The queue lives in Rust: items added by a controller as raw URIs are never accepted. */
        override fun onAddMediaItems(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
            mediaItems: MutableList<MediaItem>,
        ): ListenableFuture<MutableList<MediaItem>> =
            Futures.immediateFailedFuture(UnsupportedOperationException("Unsupported media item"))

        /**
         * System "resume" controls (API 33+) and headset play: the engine restores its own
         * session on startup, so resumption is just "the current track, at its position" —
         * no Kotlin-side session file exists anymore.
         */
        override fun onPlaybackResumption(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
            isForPlayback: Boolean,
        ): ListenableFuture<MediaSession.MediaItemsWithStartPosition> {
            val snap = backend.snapshot()
            val detail = backend.currentTrackDetail()
            return if (snap?.currentKey != null && detail != null) {
                val positionMs = (snap.positionS * 1000).toLong().coerceAtLeast(0)
                Futures.immediateFuture(
                    MediaSession.MediaItemsWithStartPosition(listOf(detail.toMediaItem()), 0, positionMs),
                )
            } else {
                Futures.immediateFailedFuture(UnsupportedOperationException("Nothing to resume"))
            }
        }
    }

    private companion object {
        const val TAG = "AzuroseMediaService"
    }
}
