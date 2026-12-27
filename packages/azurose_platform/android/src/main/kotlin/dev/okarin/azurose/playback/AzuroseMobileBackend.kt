package dev.okarin.azurose.playback

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import android.view.Surface
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MediaItem as Media3MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.io.File
import java.util.concurrent.Callable
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import uniffi.azurose_bridge.AudioFormatInfoU
import uniffi.azurose_bridge.BackendCapsU
import uniffi.azurose_bridge.BackendEventU
import uniffi.azurose_bridge.CrossfadeModeU
import uniffi.azurose_bridge.CrossfadeSwapU
import uniffi.azurose_bridge.DspChainU
import uniffi.azurose_bridge.DsdModeU
import uniffi.azurose_bridge.EngineBackendEventSink
import uniffi.azurose_bridge.EngineCommandU
import uniffi.azurose_bridge.EngineEventSink
import uniffi.azurose_bridge.FadeStepU
import uniffi.azurose_bridge.ForeignCallErrorU
import uniffi.azurose_bridge.MediaItemU
import uniffi.azurose_bridge.MediaSourceU
import uniffi.azurose_bridge.MobilePlaybackBackend
import uniffi.azurose_bridge.OutputChangeU
import uniffi.azurose_bridge.OutputErrorU
import uniffi.azurose_bridge.OutputInfoU
import uniffi.azurose_bridge.OutputRequestU
import uniffi.azurose_bridge.OutputStatusU
import uniffi.azurose_bridge.PeqStageU
import uniffi.azurose_bridge.ReplayGainTagsU
import uniffi.azurose_bridge.SettingsU
import uniffi.azurose_bridge.SnapshotU
import uniffi.azurose_bridge.StreamInfoU
import uniffi.azurose_bridge.UnitU
import uniffi.azurose_bridge.UsbHardwareVolumeDto
import uniffi.azurose_bridge.VolumeApplyU
import uniffi.azurose_bridge.engineSend
import uniffi.azurose_bridge.trackById
import dev.okarin.azurose.playback.dsd.Dsd
import dev.okarin.azurose.playback.dsp.PeqConfig
import dev.okarin.azurose.playback.usb.UsbDacController
import dev.okarin.azurose.playback.usb.UsbKeepAlive
import dev.okarin.azurose.playback.usb.UsbStatus



/**
 * The Android `MobilePlaybackBackend`: Media3/ExoPlayer behind the uniffi foreign trait
 * (WP6.2), plus the `EngineEventSink` that keeps the session player's reported state fresh
 * and the `AzurosePlayerHooks` its transport verbs delegate to.
 *
 * One instance per process ([getOrCreate]): the Flutter plugin registers it before Dart's
 * first `init`, the media service drives the same object when it starts the engine, and
 * a player swap (shared <-> USB-direct output) keeps the session wrapper pointed at the
 * live ExoPlayer via [onPlayerSwapped].
 *
 * Threading (the trait contract in `azurose-bridge/src/uniffi_api/backend.rs`): sync calls
 * arrive on engine threads and only post to the main thread; the wrapper-thread calls
 * (`selectOutput`, `outputs`, `status`, …) may block briefly. Track-detail enrichment on
 * `load` runs on [io] (it calls the blocking uniffi `trackById` twin, which must never run
 * on an engine/backend callback thread). Position polling runs on the main handler at the
 * engine's poll interval. First creation ([getOrCreate] building the ExoPlayer) must happen
 * on the main thread (plugin attach / service `onCreate`).
 *
 * WP6.3 window + fade execution (decisions stay in the Rust engine): the main player holds a
 * two-item ExoPlayer window `[current, next?]` — `setNext` inserts/replaces/removes only the
 * item after the current one, never touching the playing item, and an automatic transition
 * into it is reported as `advanced` for the engine to follow or reload. While a fade applies
 * the engine hands no window next; `beginCrossfade` instead starts a second ExoPlayer (the
 * spare) and runs the equal-power curve on the main handler (the legacy `CrossfadeFsm`
 * timing: the curve starts when the spare is ready, re-based so it still ends with the
 * outgoing track), then swaps the players and reports `crossfade_completed`. Queue
 * ownership, repeat/shuffle and the fade *decision* never enter this class.
 */
class AzuroseMobileBackend private constructor(context: Context) :
    MobilePlaybackBackend, EngineEventSink, AzurosePlayerHooks {

    internal val appContext: Context = context.applicationContext
    internal val main = Handler(Looper.getMainLooper())
    internal val streamPreloader = GooglevideoPreloadCoordinator(
        cacheDir = File(appContext.cacheDir, "azurose-stream-buf"),
        transportFactory = { GooglevideoDataSource.createDefaultRangeTransport() },
        onWarning = { Log.w(TAG, it) },
        purgeAsync = true,
    )
    internal val factory = PlayerFactory(appContext, streamPreloader)
    internal val mediaSources = PlaybackMediaSources(appContext, streamPreloader)
    private val videoOutput: VideoOutputController<Surface> = VideoOutputController(
        attach = { surface ->
            postToMain {
                if (!released && videoOutput.enabled && videoOutput.surface === surface) {
                    attachVideoSurfaceToHandleOnMain(handle)
                }
            }
        },
        detach = {
            postToMain {
                if (!released) attachVideoSurfaceToHandleOnMain(handle)
            }
        },
    )
    internal val io = Executors.newSingleThreadExecutor { r ->
        Thread(r, "azurose-backend-io").apply { isDaemon = true }
    }
    internal val usbController = UsbDacController(appContext)
    internal val keepAlive = UsbKeepAlive(appContext)

    /**
     * The user wants Direct USB output (the engine selected `usb-direct`). Kept across a
     * missing/unplugged DAC and a startup fallback to shared output (request.live = false), so
     * plugging the DAC back in restores Direct USB; a user switch to a shared output clears it.
     */
    @Volatile
    internal var usbDirectPreferred: Boolean = false

    /** Last track format the open/selected DAC rejected; skips retrying Direct for that format. */
    @Volatile
    internal var rejectedUsbFormat: UsbFormatKey? = null

    /** Planned USB session close while the main thread is blocked: ignore sink errors it causes. */
    @Volatile
    internal var usbTeardownInProgress: Boolean = false

    /** Coalesces ReplayGain dB writes for the DAC Feature Unit (EP0 transfers can take ~1 s). */
    private val usbRgLock = Any()
    private var usbRgPendingDb: Float? = null
    private var usbRgDraining: Boolean = false

    @Volatile
    internal var handle: PlayerHandle = factory.create(handlesAudioFocus = true)

    @Volatile
    internal var sink: EngineBackendEventSink? = null

    @Volatile
    internal var started = false

    @Volatile
    private var cachedSnapshot: SnapshotU? = null

    @Volatile
    private var usbVolumeState: UsbHardwareVolumeDto? = null

    @Volatile
    internal var settings: SettingsU? = null

    @Volatile
    internal var lastEngineVolume: Float = 1f

    /** Engine mute state, mirrored here so volume/load/swap paths can never unmute. */
    @Volatile
    internal var isMuted: Boolean = false

    /** Set by `shutdown`: in-flight loads must not resurrect a released player. */
    @Volatile
    internal var released: Boolean = false

    /** Seek/pause overrides arriving while a `load` enrichment is in flight (review race). */
    @Volatile
    private var pendingSeekMs: Long? = null

    @Volatile
    private var pendingPausedOverride: Boolean? = null

    /** Autoplay requested by the latest `load`, and the `loadSeq` already applied on `main`. */
    @Volatile
    private var inFlightAutoplay: Boolean = false

    /**
     * Set synchronously by fade-aborting calls (`cancelCrossfade`, `load`, `stop`, user seek)
     * on their caller thread, so a commit already queued on `main` can still stand down. The
     * main-thread fade state itself is [fadeActiveMain].
     */
    @Volatile
    internal var fadeAborted: Boolean = false

    /** Whether a fade is running, readable from engine/session threads (main owns the truth). */
    @Volatile
    internal var fadeInProgress: Boolean = false

    /** Decoded format of the current item, cached on `main` for status reads off-thread. */
    @Volatile
    internal var cachedAudioFormatU: AudioFormatInfoU? = null

    /**
     * A fade-abort reason recorded synchronously by a user action (`onUserSeek`, reload)
     * whose `crossfade_failed` must reach the engine even if the fade ticker or the
     * end-of-media path ends the fade first. Consumed exactly once, on `main`.
     */
    @Volatile
    internal var pendingAbortReason: String? = null

    internal var appliedLoadSeq: Int = 0

    @Volatile
    internal var currentBits: Int = 0

    @Volatile
    internal var currentIsStream: Boolean = false

    /** True when the current queue item is a DSD track (even if decoded to PCM on this output). */
    @Volatile
    internal var currentIsDsd: Boolean = false

    /** Set by the service: point the session wrapper at the swapped-in ExoPlayer. */
    @Volatile
    var onPlayerSwapped: ((Player) -> Unit)? = null

    /** True while [AzuroseMediaService] is alive with an attached session. */
    @Volatile
    var mediaServiceAlive: Boolean = false
        private set

    internal var startMediaService: () -> Unit = {
        runCatching {
            appContext.startService(Intent(appContext, AzuroseMediaService::class.java))
        }.onFailure { Log.w(TAG, "startMediaService failed: ${it.message}") }
    }

    fun onMediaServiceAttached(attached: Boolean) {
        mediaServiceAlive = attached
        if (!attached) {
            main.post { lastSessionProjection = null }
        }
    }

    private fun ensureMediaServiceForPlayback() {
        if (BackendPolicies.shouldStartMediaServiceForPlayback(released, mediaServiceAlive)) {
            startMediaService()
        }
    }

    override var onStateChanged: (() -> Unit)? = null

    // Main-thread playback bookkeeping (only touched inside main.post blocks).
    internal var lastSessionProjection: SessionStateProjection? = null
    internal var currentItemKey: String? = null
    internal var fileLoadedKey: String? = null
    internal var currentItemGain: ReplayGainTagsU? = null
    internal var currentGainDb: Double? = null

    /** Written on `main`, read on wrapper threads (`beginCrossfade`'s DSD check). */
    @Volatile
    internal var currentDetail: uniffi.azurose_bridge.TrackDetailU? = null
    @Volatile
    internal var lastDspChain: DspChainU? = null
    internal var lastPolledPositionMs: Long = -1L
    internal var lastEmittedDurationMs: Long = -1L

    // Two-item window bookkeeping (main thread only). `windowNextKey` is the key sitting at
    // `currentIndex + 1` in the timeline; `pendingNext*` is the last `setNext` the engine
    // handed us, kept with the load generation it belongs to and installed (after enrichment)
    // whenever the window can take it.
    internal var windowNextKey: String? = null
    internal var pendingNextItem: MediaItemU? = null
    internal var pendingNextSeq: Int = -1
    internal var pendingNextDetail: uniffi.azurose_bridge.TrackDetailU? = null
    private var pendingNextGainDb: Double? = null

    // BackendDriven crossfade state (main thread only; mirrors of the running flag above).
    internal var spareHandle: PlayerHandle? = null
    internal var fadeActiveMain: Boolean = false
    internal var fadeKey: String? = null
    internal var fadeNextItem: MediaItemU? = null
    internal var fadeNextDetail: uniffi.azurose_bridge.TrackDetailU? = null
    internal var fadeNextGainDb: Double? = null
    internal var fadeDurationMs: Long = 0L
    internal var fadeBeginAtMs: Long = 0L
    internal var fadeStartedAtMs: Long = 0L
    internal var awaitingSpareReady: Boolean = false
    internal var spareItemSet: Boolean = false

    @Volatile
    private var pollIntervalMs: Long = 250L

    private val loadSeq = AtomicInteger(0)
    private val seekGen = AtomicInteger(0)
    private val pauseGen = AtomicInteger(0)

    internal val playerListener = object : Player.Listener {
        override fun onPlaybackStateChanged(playbackState: Int) {
            when (playbackState) {
                Player.STATE_READY -> {
                    val key = currentItemKey
                    if (key != null && fileLoadedKey != key) {
                        fileLoadedKey = key
                        emit(backendEvent("file_loaded"))
                    }
                    emit(backendEvent("buffering") { buffering = false })
                    cacheAudioFormat(handle.exo.audioFormat, emitEvent = true)
                    val durMs = handle.exo.duration
                    if (durMs > 0 && durMs != C.TIME_UNSET && durMs != lastEmittedDurationMs) {
                        lastEmittedDurationMs = durMs
                        emit(backendEvent("duration") { durationS = durMs / 1000.0 })
                    }
                }
                Player.STATE_BUFFERING -> emit(backendEvent("buffering") { buffering = true })
                Player.STATE_ENDED -> {
                    // The outgoing track ended a hair before the fade did: complete the fade
                    // now and report the completion *instead of* `ended` (the engine must not
                    // also step its queue). A spare that never got an item cannot commit:
                    // report the fade as failed *before* `ended`, otherwise the engine still
                    // believes a fade is active, ignores this `ended`, and stalls forever.
                    if (fadeActiveMain && commitFadeOnMain()) return
                    if (fadeActiveMain) {
                        val reason = pendingAbortReason
                            ?: if (!fadeAborted) "outgoing track ended before spare was ready" else null
                        if (reason != null) {
                            abandonFadeOnMain(reason)
                        } else {
                            cancelFadeOnMain()
                        }
                    }
                    clearPendingNext()
                    emit(backendEvent("ended"))
                }
                else -> Unit
            }
            syncPollLoopOnMain()
            syncUsbKeepAliveOnMain()
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            syncPollLoopOnMain()
            syncUsbKeepAliveOnMain()
        }

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (playWhenReady) {
                // If Android stopped the idle media service before playback began, bring it
                // back so Media3 attaches its MediaSession/notification/Dynamic Island.
                ensureMediaServiceForPlayback()
            } else if (fadeActiveMain && reason != Player.PLAY_WHEN_READY_CHANGE_REASON_END_OF_MEDIA_ITEM) {
                // Paused (or stopped) mid-fade by any path that bypasses the engine's
                // toggle (session player, audio focus): give up the fade, the outgoing
                // track keeps its place and volume (legacy `onIsPlayingChanged`).
                cancelFadeOnMain()
            }
            // STATE_ENDED also flips playWhenReady bookkeeping in ExoPlayer; the engine
            // handles Ended/pause ordering, so report the pause verbatim.
            syncUsbKeepAliveOnMain()
            emit(backendEvent("pause") { paused = !playWhenReady })
        }

        override fun onMediaItemTransition(mediaItem: Media3MediaItem?, reason: Int) {
            // An automatic move into the window's next item is a gapless advance. Report the
            // item actually entered: the engine follows it when it is still the intended
            // next, reloads the intended one when the queue changed at the boundary, and
            // stops when there is none (legacy `onAutoAdvance`).
            if (reason != Player.MEDIA_ITEM_TRANSITION_REASON_AUTO || fadeActiveMain) return
            val key = mediaItem?.mediaId ?: return
            val wasWindowNext = key == windowNextKey
            if (wasWindowNext) {
                streamPreloader.promoteNextToCurrent(
                    expectedUrl = (pendingNextItem?.source as? MediaSourceU.Stream)?.url,
                    suppressNextPreload = pendingNextItem?.source is MediaSourceU.StreamWithVideo,
                )
                currentDetail = pendingNextDetail
                currentItemGain = pendingNextItem?.gain
                currentGainDb = pendingNextGainDb
                currentBits = pendingNextItem?.bitsPerSample ?: currentBits
                currentIsDsd = pendingNextDetail?.let { Dsd.isDsdRate(it.sampleRate) } ?: false
            } else {
                streamPreloader.setCurrentAudioUrl(null)
                currentDetail = null
                currentItemGain = null
                currentGainDb = null
                currentIsDsd = false
            }
            // The new item's gain applies from this boundary (processor boost sync, volume
            // attenuation posted), exactly as `commitFadeOnMain` does for a fade.
            applyReplayGainForCurrent()
            windowNextKey = null
            clearPendingNext()
            currentItemKey = key
            fileLoadedKey = null
            lastPolledPositionMs = -1L
            lastEmittedDurationMs = -1L
            cachedAudioFormatU = null
            // Keep the window at `[current, next?]`: items already played are dropped.
            val ci = handle.exo.currentMediaItemIndex
            if (ci > 0) handle.exo.removeMediaItems(0, ci)
            emit(backendEvent("advanced") { this.key = key })
        }

        override fun onPlayerError(error: PlaybackException) {
            // The second player of a fade must not keep playing under a failed primary.
            if (fadeActiveMain) cancelFadeOnMain()
            emit(
                backendEvent("error") {
                    key = currentItemKey
                    this.reason = error.message ?: "playback error"
                    errorKind = "playback"
                },
            )
        }
    }

    /** Watches the incoming (spare) player: ready starts the curve; failure abandons the fade. */
    internal val spareListener = object : Player.Listener {
        override fun onPlaybackStateChanged(playbackState: Int) {
            if (playbackState == Player.STATE_READY && fadeActiveMain && awaitingSpareReady) {
                onSpareReadyOnMain()
            } else if (playbackState == Player.STATE_ENDED && fadeActiveMain && spareItemSet) {
                // The incoming track is shorter than the fade: promote what is left of it.
                if (!commitFadeOnMain()) {
                    val reason = pendingAbortReason
                        ?: if (!fadeAborted) "incoming track ended during fade" else null
                    if (reason != null) abandonFadeOnMain(reason) else cancelFadeOnMain()
                }
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            if (fadeActiveMain) {
                abandonFadeOnMain(error.message ?: "incoming track failed")
            }
        }
    }

    internal val fadeTicker = object : Runnable {
        override fun run() {
            if (!fadeActiveMain || fadeAborted) {
                // An aborted fade whose abort reason a user action recorded must still
                // report `crossfade_failed` (the seek/reload paths post their own blocks,
                // but this ticker may run first and must not swallow the reason).
                if (fadeActiveMain) {
                    val reason = pendingAbortReason
                    if (reason != null) {
                        abandonFadeOnMain(reason)
                    } else {
                        cancelFadeOnMain()
                    }
                }
                return
            }
            val t = if (fadeDurationMs <= 0) {
                1.0
            } else {
                ((SystemClock.elapsedRealtime() - fadeStartedAtMs).toDouble() / fadeDurationMs).coerceIn(0.0, 1.0)
            }
            applyFadeGains(t)
            if (t >= 1.0) {
                if (!commitFadeOnMain()) {
                    abandonFadeOnMain("fade could not complete")
                }
            } else {
                main.postDelayed(this, FADE_TICK_MS)
            }
        }
    }

    /** Releases the idle spare ExoPlayer after a grace window so it does not hold RAM forever. */
    internal val spareIdleRelease = Runnable {
        if (!fadeActiveMain && !released) {
            releaseSpareOnMain()
        }
    }

    /** The incoming track never became ready: play the outgoing one out, no fade (legacy stall). */
    internal val spareStall = Runnable {
        if (fadeActiveMain && awaitingSpareReady && !released) {
            abandonFadeOnMain("incoming track not ready")
        }
    }

    private fun syncPollLoopOnMain() {
        main.removeCallbacks(pollRunnable)
        if (!started || released || pollIntervalMs <= 0) return
        val exo = handle.exo
        if (exo.isPlaying || exo.playbackState == Player.STATE_BUFFERING) {
            main.post(pollRunnable)
        }
    }

    internal fun syncUsbKeepAliveOnMain() {
        val exo = handle.exo
        val state = exo.playbackState
        val activePlayback = exo.playWhenReady &&
            (state == Player.STATE_READY || state == Player.STATE_BUFFERING)
        val shouldRun = !released &&
            handle.usbDirect &&
            settings?.androidUsbKeepAlive == true &&
            activePlayback
        if (shouldRun) keepAlive.start() else keepAlive.stop()
    }

    private val pollRunnable = object : Runnable {
        override fun run() {
            if (!started || released) return
            val exo = handle.exo
            val state = exo.playbackState
            if (state == Player.STATE_READY || state == Player.STATE_BUFFERING) {
                // Media3 1.11 has no format-change listener callback; the poll caches it.
                cacheAudioFormat(exo.audioFormat, emitEvent = true)
                val posMs = exo.currentPosition
                if (posMs != lastPolledPositionMs) {
                    lastPolledPositionMs = posMs
                    emit(backendEvent("position") { positionS = posMs / 1000.0 })
                }
                val durMs = exo.duration
                if (durMs > 0 && durMs != C.TIME_UNSET && durMs != lastEmittedDurationMs) {
                    lastEmittedDurationMs = durMs
                    emit(backendEvent("duration") { durationS = durMs / 1000.0 })
                }
            }
            if (pollIntervalMs > 0 && (exo.isPlaying || state == Player.STATE_BUFFERING)) {
                main.postDelayed(this, pollIntervalMs)
            }
        }
    }

    private val routeWatcher = AudioRouteWatcher(appContext, main, {
        usbController.suppressesUsbRouteEvents()
    }) { connected, _ ->
        // A headphone-class device appearing must never blast the speaker: pause (the
        // listener reports it to the engine). Route *policy* beyond this is WP6.3's.
        if (connected && handle.exo.isPlaying) {
            main.post { handle.exo.playWhenReady = false }
        }
    }

    init {
        handle.exo.addListener(playerListener)
        attachVideoSurfaceToHandleOnMain(handle)
        usbController.onHardwareVolumeChanged = { v ->
            usbVolumeState = v
            main.post { notifySessionStateIfChangedOnMain() }
        }
        usbController.start(
            // All USB controller state changes share its serial executor (EP0 volume, close,
            // claim/open, detach): they can block and must never interleave.
            onChanged = {
                // A newly attached DAC (or a freshly granted permission) invalidates any cached
                // unsupported format: try Direct USB again for the current track.
                rejectedUsbFormat = null
                submitUsb { resyncUsbSession() }
            },
            onDetachedWhileActive = {
                main.post { onUsbDetachedWhileActive() }
            },
            onAudioDeviceAttached = {
                main.post { if (usbDirectPreferred && handle.exo.playWhenReady) handle.exo.playWhenReady = false }
            },
            onAudioDeviceDetached = {
                main.post { if (usbDirectPreferred && handle.exo.playWhenReady) handle.exo.playWhenReady = false }
            },
        )
        routeWatcher.start()
    }

    // ----------------------------------------------------------------------------------
    // MobilePlaybackBackend (called from Rust; see the threading contract above)
    // ----------------------------------------------------------------------------------

    override fun caps(): BackendCapsU = BackendCapsU(
        bitPerfect = uniffi.azurose_bridge.BitPerfectU.UNVERIFIED,
        // WP6.3: the two-item ExoPlayer window advances gaplessly, and the engine drives
        // fades through `beginCrossfade` (this backend runs the curve). Direct USB still
        // suppresses fades engine-side (`usb-direct` is a direct id now) and defensively
        // in `beginCrossfade`.
        gapless = true,
        crossfade = CrossfadeModeU.BACKEND_DRIVEN,
        peqStage = PeqStageU.BACKEND,
        dsd = DsdModeU.PCM_CONVERT,
        hwVolume = true,
        video = true,
    )

    override fun start(sink: EngineBackendEventSink) {
        this.sink = sink
        started = true
        applyUsbSettings()
        postToMain { syncPollLoopOnMain() }
    }

    override fun isRunning(): Boolean = started

    override fun ensureRunning(): Boolean {
        if (!started) {
            started = true
            postToMain { syncPollLoopOnMain() }
        }
        return true
    }

    override fun selectOutput(request: OutputRequestU): OutputChangeU {
        isMuted = request.muted
        // Our own menu id is "usb-direct", now a direct id engine-side too (`OutputId::Direct`),
        // so the mode already arrives as "direct"; the id check stays as a belt-and-braces for
        // a shared-mode request that still means our DAC (see outputs()).
        val direct = request.mode == "direct" || request.id == USB_DIRECT_ID
        lastEngineVolume = request.volume.toFloat().coerceIn(0f, 1f)
        usbDirectPreferred = BackendPolicies.nextDirectPreference(
            previous = usbDirectPreferred,
            requestDirect = direct,
            live = request.live,
        )
        if (!direct) {
            // Stop the USB sink first, but hold shared playback until the DAC's exclusive claim
            // is released and the kernel driver reattached: starting system output earlier can
            // route it to a still-detached USB DAC.
            val usbCloseDone = AtomicBoolean(false)
            val swap = swapToShared(deferPlaybackUntil = usbCloseDone)
            markUsbTeardownIfLive(swap.swapped, "Leaving USB Direct")
            waitForUsbClose(reconnectKernel = true)
            usbCloseDone.set(true)
            if (swap.swapped && swap.wasPlaying) resumeSharedPlayback()
            applyVolumeToCurrentPlayer()
            return OutputChangeU(status = currentOutputStatus(), volume = null, muted = null)
        }
        val trackRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
        val trackChannels = currentDetail?.channels?.takeIf { it > 0 }
            ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
            ?: 2
        rejectedUsbFormat = null
        val syncStatus = syncUsbOffMain(trackRate, trackChannels, autoRequestPermission = true)
            ?: throw OutputErrorU.Backend("USB controller unavailable")
        if (syncStatus is UsbStatus.UnsupportedRate) {
            rejectedUsbFormat = UsbFormatKey.of(syncStatus.trackRate, trackChannels)
        }
        return when (val st = syncStatus) {
            is UsbStatus.Ready, is UsbStatus.Active -> {
                ensureUsbPlayer()
                if (usbController.hasHardwareVolume()) {
                    submitUsb {
                        usbController.setHardwareVolume(
                            if (isMuted) 0f else lastEngineVolume.coerceIn(0f, 1f),
                        )
                    }
                }
                OutputChangeU(status = currentOutputStatus(), volume = null, muted = null)
            }
            is UsbStatus.PermissionRequired -> throw OutputErrorU.Backend(
                "USB permission required for ${st.device}; grant it from the USB dialog",
            )
            is UsbStatus.Failed -> throw OutputErrorU.Backend(st.reason)
            is UsbStatus.UnsupportedRate -> throw OutputErrorU.Backend(
                "USB DAC cannot play ${st.trackRate} Hz",
            )
            else -> {
                // No DAC (anymore): refuse the direct request instead of silently returning a
                // shared-output success. The engine then applies its Direct startup fallback
                // (system output, setting kept) / switch notice — the same semantics as a
                // missing Direct ALSA card on desktop — and `is_direct_output` stops gating
                // crossfade/DSP for a DAC that is not actually playing.
                throw OutputErrorU.Backend("USB DAC not available")
            }
        }
    }

    override fun outputs(): List<OutputInfoU> {
        val list = mutableListOf(OutputInfoU(id = "auto", label = "System default", isDirect = false))
        if (usbController.hasOpenSession() || usbController.hasHardwareVolume() || dacPresent()) {
            list += OutputInfoU(id = USB_DIRECT_ID, label = "USB DAC (direct)", isDirect = true)
        }
        return list
    }

    override fun status(): OutputStatusU = currentOutputStatus()

    override fun savedOutputReplacement(saved: String): String? {
        // `usb-direct` itself is never rewritten here: with no DAC attached, `selectOutput`
        // refuses it and the engine falls back to the system output for this session
        // (`output_override`) while preserving the saved setting for when the DAC returns.
        // Only the legacy `"usb"` spelling migrates to the current id (or `auto`).
        val dacAvailable = usbController.hasOpenSession() || dacPresent()
        return BackendPolicies.savedReplacementFor(saved, dacAvailable)
    }

    override fun waitForCardFree(): UnitU {
        // Android USB host claiming is ours alone via the session; nothing else to wait for.
        return UnitU()
    }

    override fun load(item: MediaItemU, startMs: ULong, autoplay: Boolean) {
        // A fresh load supersedes any running fade (the engine cancels it too; this sync
        // flag also stops a commit already queued on `main`).
        fadeAborted = true
        pendingAbortReason = null
        // A fresh load supersedes any override recorded for the previous item; overrides
        // recorded after this point belong to this load (see applyLoad).
        pendingSeekMs = null
        pendingPausedOverride = null
        seekGen.incrementAndGet()
        pauseGen.incrementAndGet()
        inFlightAutoplay = autoplay
        val seq = loadSeq.incrementAndGet()
        currentBits = item.bitsPerSample
        currentIsStream = item.source is MediaSourceU.Stream || item.source is MediaSourceU.StreamWithVideo
        val startPositionMs = startMs.toLong().coerceAtLeast(0)
        val loadStartedNs = System.nanoTime()
        // Kick off googlevideo chunk 0 prefill (audio stream or parallel MV head buffers)
        // immediately, overlapping network I/O with trackById enrichment and main-thread dispatch.
        syncStreamPreloaderForSource(item.source)
        // Enrich on IO: the detail (metadata/artwork/replay-gain) needs the blocking
        // trackById twin, which must not run on this (engine) thread.
        io.submit {
            val detail = runCatching { trackById(item.key) }.getOrNull()
            val enrichMs = (System.nanoTime() - loadStartedNs) / 1_000_000L
            // Jump ahead of queued Flutter/snapshot main-thread messages so ExoPlayer starts
            // preparing immediately; `loadSeq` guards stop/pause/seek against out-of-order runs.
            main.postAtFrontOfQueue {
                if (seq != loadSeq.get()) return@postAtFrontOfQueue // superseded by a newer load
                appliedLoadSeq = seq
                val dispatchMs = (System.nanoTime() - loadStartedNs) / 1_000_000L
                Log.d(TAG, "applyLoad key=${item.key} enrich_ms=$enrichMs total_ms=$dispatchMs")
                applyLoad(item, detail, startPositionMs, autoplay, seq)
            }
        }
    }

    private fun syncStreamPreloaderForSource(source: MediaSourceU) {
        when (source) {
            is MediaSourceU.Stream -> streamPreloader.setCurrentAudioUrl(
                url = source.url,
                suppressNextPreload = false,
            )
            is MediaSourceU.StreamWithVideo -> streamPreloader.setCurrentVideoUrls(
                videoUrl = source.videoUrl,
                audioUrl = source.audioUrl,
            )
            else -> streamPreloader.setCurrentAudioUrl(
                url = null,
                suppressNextPreload = false,
            )
        }
    }

    private fun applyLoad(
        item: MediaItemU,
        detail: uniffi.azurose_bridge.TrackDetailU?,
        startPositionMs: Long,
        autoplay: Boolean,
        seq: Int,
    ) {
        if (released) return // shutdown raced this load; the player is gone
        if (fadeActiveMain) cancelFadeOnMain()
        currentItemKey = item.key
        currentDetail = detail
        currentItemGain = item.gain
        currentIsDsd = detail?.let { Dsd.isDsdRate(it.sampleRate) } ?: false
        fileLoadedKey = null
        lastPolledPositionMs = -1L
        lastEmittedDurationMs = -1L
        cachedAudioFormatU = null
        // Direct USB: if the DAC's hardware clock cannot run the new track natively (or any
        // routed DSD form), drop to shared output before ExoPlayer prepares the USB sink. The
        // session is closed after the USB player is released, so the kernel driver can serve
        // the shared output again (legacy closed/swapped synchronously on UnsupportedRate).
        if (detail != null) {
            val rate = detail.sampleRate
            val channels = detail.channels.takeIf { it > 0 } ?: 2
            // Update the per-track gain before a fallback swap so the shared player gets the
            // new track's stage, and skip carrying/preparing the old window only to replace it.
            currentGainDb = gainDbFor(item.gain, detail)
            if (!BackendPolicies.directUsbAllowsTrack(handle.usbDirect, rate) { usbController.supportsTrack(rate, channels) }) {
                Log.w(TAG, "USB DAC cannot play ${rate}Hz/${channels}ch; falling back to shared output")
                rejectedUsbFormat = UsbFormatKey.of(rate, channels)
                fallbackFromUsb(
                    closeSession = true,
                    reconnectKernel = true,
                    notifyEngine = false,
                    reason = "unsupported track format",
                    carryWindow = false,
                )
            }
        }
        syncStreamPreloaderForSource(item.source)
        val mediaItem = mediaItemFor(item, detail)
        // A `setNext` recorded after this load began (the engine syncs the next slot right
        // after `load`, while enrichment is in flight) joins the initial window; one from
        // before this load belonged to the previous track and is dropped.
        val window = mutableListOf(mediaItem)
        if (pendingNextSeq == seq && pendingNextItem != null) {
            val nextItem = pendingNextItem!!
            window += mediaItemFor(nextItem, pendingNextDetail)
            windowNextKey = nextItem.key
            streamPreloader.setNextAudioUrl((nextItem.source as? MediaSourceU.Stream)?.url)
        } else {
            clearPendingNext()
            windowNextKey = null
            streamPreloader.setNextAudioUrl(null)
        }
        val exo = handle.exo
        // Overrides recorded while enrichment was in flight (seek/pause during load)
        // win over the load's own start/autoplay (review race fix).
        val effectiveStartMs = pendingSeekMs ?: startPositionMs
        val effectiveAutoplay = pendingPausedOverride?.let { !it } ?: autoplay
        if (pendingSeekMs != null) {
            pendingSeekMs = null
            seekGen.incrementAndGet()
        }
        if (pendingPausedOverride != null) {
            pendingPausedOverride = null
            pauseGen.incrementAndGet()
        }
        // Gain first, then the volume synchronously on `main` before prepare/play: the new
        // item must never sound even a frame at the previous track's ReplayGain attenuation.
        applyReplayGain(item, detail)
        exo.setMediaSources(mediaSources.sourcesFor(window), 0, effectiveStartMs)
        if (!handle.usbDirect) exo.volume = effectiveVolume()
        exo.prepare()
        exo.playWhenReady = effectiveAutoplay
        if (effectiveAutoplay) ensureMediaServiceForPlayback()
        applyVolumeToCurrentPlayer()
        // A previous track may have fallen back to shared because the DAC rejected its format:
        // try Direct USB again for this new track (never retrying a format still cached rejected).
        val retryRate = detail?.sampleRate ?: 0
        val retryChannels = detail?.channels?.takeIf { it > 0 } ?: 2
        if (
            BackendPolicies.shouldRetryDirectUsb(
                usbDirectPreferred,
                handle.usbDirect,
                retryRate,
                retryChannels,
                rejectedUsbFormat,
            )
        ) {
            submitUsb { resyncUsbSession() }
        }
    }

    override fun setNext(item: MediaItemU?) {
        // The engine syncs the gapless slot from its own thread; the generation it belongs
        // to is captured now so a sync for a superseded load cannot land in the new window.
        val seqAtCall = loadSeq.get()
        main.post { applySetNext(item, seqAtCall) }
    }

    /** Records the engine's next slot and installs it in the window when possible (main). */
    private fun applySetNext(item: MediaItemU?, seqAtCall: Int) {
        if (released) return
        if (seqAtCall != loadSeq.get() && seqAtCall != appliedLoadSeq) return // stale sync
        pendingNextItem = item
        pendingNextSeq = seqAtCall
        pendingNextDetail = null
        pendingNextGainDb = item?.let { gainDbFor(it.gain, null) }
        if (item == null) {
            removeWindowNextOnMain()
            return
        }
        if (fadeActiveMain) return // recorded only; applied on fade abort, dropped on commit
        enrichNext(item, seqAtCall)
    }

    /** Enriches the next item on IO, then installs/replaces it at `currentIndex + 1` (main). */
    internal fun enrichNext(item: MediaItemU, seqAtCall: Int) {
        io.submit {
            val detail = runCatching { trackById(item.key) }.getOrNull()
            main.post {
                if (released || pendingNextItem?.key != item.key || pendingNextSeq != seqAtCall) return@post
                pendingNextDetail = detail
                pendingNextGainDb = gainDbFor(item.gain, detail)
                if (appliedLoadSeq == seqAtCall && !fadeActiveMain) {
                    installWindowNextOnMain(item, detail)
                }
            }
        }
    }

    /** Puts [item] directly after the current timeline item, replacing any previous next. */
    internal fun installWindowNextOnMain(item: MediaItemU, detail: uniffi.azurose_bridge.TrackDetailU?) {
        val exo = handle.exo
        if (exo.mediaItemCount == 0) return
        if (detail != null) {
            val rate = detail.sampleRate
            val channels = detail.channels.takeIf { it > 0 } ?: 2
            if (!BackendPolicies.directUsbAllowsTrack(handle.usbDirect, rate) { usbController.supportsTrack(rate, channels) }) {
                // ExoPlayer would reconfigure the USB clock inside its gapless transition and
                // fail the sink mid-advance. Withhold the window next; the outgoing track
                // ends cleanly and the engine's next load falls back through applyLoad.
                Log.w(TAG, "USB DAC cannot play next track at ${rate}Hz/${channels}ch gaplessly; not appending")
                removeWindowNextOnMain()
                return
            }
        }
        val ci = exo.currentMediaItemIndex.coerceIn(0, exo.mediaItemCount - 1)
        if (ci > 0) exo.removeMediaItems(0, ci)
        val media = mediaItemFor(item, detail)
        val at = exo.currentMediaItemIndex + 1
        if (exo.mediaItemCount > at) exo.removeMediaItems(at, exo.mediaItemCount)
        exo.addMediaSource(mediaSources.sourceFor(media))
        windowNextKey = item.key
        streamPreloader.setNextAudioUrl((item.source as? MediaSourceU.Stream)?.url)
    }

    private fun removeWindowNextOnMain() {
        val exo = handle.exo
        val at = exo.currentMediaItemIndex + 1
        if (exo.mediaItemCount > at) exo.removeMediaItems(at, exo.mediaItemCount)
        windowNextKey = null
        streamPreloader.setNextAudioUrl(null)
    }

    internal fun clearPendingNext() {
        pendingNextItem = null
        pendingNextSeq = -1
        pendingNextDetail = null
        pendingNextGainDb = null
    }

    override fun isStream(): Boolean = currentIsStream

    override fun setPaused(paused: Boolean) {
        val seq = loadSeq.get()
        val gen = pauseGen.incrementAndGet()
        pendingPausedOverride = paused
        main.post {
            if (seq != loadSeq.get() || gen != pauseGen.get()) return@post
            if (paused && fadeActiveMain) cancelFadeOnMain()
            handle.exo.playWhenReady = !paused
        }
    }

    override fun togglePause() {
        val seq = loadSeq.get()
        main.post {
            if (seq != loadSeq.get()) return@post // superseded by a newer load or stop
            if (appliedLoadSeq != seq) {
                // Enrichment is still in flight: toggle against the in-flight load's autoplay
                // rather than the previous track/idle `exo.playWhenReady`.
                val currentlyPaused = pendingPausedOverride ?: !inFlightAutoplay
                pendingPausedOverride = !currentlyPaused
            } else {
                val nowPaused = handle.exo.playWhenReady
                if (nowPaused && fadeActiveMain) cancelFadeOnMain()
                handle.exo.playWhenReady = !nowPaused
                pendingPausedOverride = !handle.exo.playWhenReady
            }
        }
    }

    override fun seek(positionMs: ULong) {
        val seq = loadSeq.get()
        val gen = seekGen.incrementAndGet()
        val ms = positionMs.toLong().coerceAtLeast(0)
        pendingSeekMs = ms
        main.post {
            if (seq != loadSeq.get() || gen != seekGen.get()) return@post
            if (fadeActiveMain) cancelFadeOnMain()
            handle.exo.seekTo(ms)
        }
    }

    override fun stop() {
        fadeAborted = true
        pendingAbortReason = null
        // Invalidate any in-flight load enrichment so it cannot resurrect playback
        // after the stop (review race fix).
        val stopSeq = loadSeq.incrementAndGet()
        pendingSeekMs = null
        pendingPausedOverride = null
        seekGen.incrementAndGet()
        pauseGen.incrementAndGet()
        main.post {
            if (stopSeq != loadSeq.get()) return@post // superseded by a newer load
            if (fadeActiveMain) cancelFadeOnMain()
            clearPendingNext()
            windowNextKey = null
            streamPreloader.clear()
            handle.exo.stop()
        }
    }

    override fun setVolume(linear: Double): VolumeApplyU {
        lastEngineVolume = linear.toFloat().coerceIn(0f, 1f)
        if (handle.usbDirect && usbController.hasHardwareVolume()) {
            // EP0 transfers can take ~1 s: never block the coordinator thread on them.
            // While muted the DAC stays at 0; the new level lands on unmute.
            submitUsb {
                usbController.setHardwareVolume(if (isMuted) 0f else lastEngineVolume)
            }
            return VolumeApplyU.APPLIED
        }
        if (handle.usbDirect) {
            // The USB sink never scales samples (bit-perfect): volume is locked at 100%.
            return VolumeApplyU.LOCKED
        }
        applyVolumeToCurrentPlayer()
        return VolumeApplyU.APPLIED
    }

    override fun setMute(muted: Boolean) {
        isMuted = muted
        if (handle.usbDirect && usbController.hasHardwareVolume()) {
            val target = if (muted) 0f else lastEngineVolume
            submitUsb { usbController.setHardwareVolume(target) }
            return
        }
        main.post {
            // Mid-fade the curve owns both volumes (it reads the new mute next tick).
            if (fadeActiveMain) return@post
            handle.exo.volume = effectiveVolume()
        }
    }

    override fun setDsp(chain: DspChainU) {
        lastDspChain = chain
        main.post { applyDsp(chain) }
    }

    override fun setPollInterval(intervalMs: ULong) {
        pollIntervalMs = intervalMs.toLong().coerceIn(0, 5_000)
        postToMain { syncPollLoopOnMain() }
    }

    override fun beginCrossfade(next: MediaItemU, durationMs: ULong): UnitU {
        // Runs on a wrapper thread (see the trait threading contract): the fade itself is
        // set up on `main` and this call waits (bounded) for that setup only — the curve
        // then advances on the handler. Refusals are failures the engine turns into its
        // gapless fallback; the engine's own policy (same-album, repeat-one, direct) is
        // the primary gate, these checks defend the audio paths fades cannot run on.
        if (released) throw ForeignCallErrorU.Failed("backend released")
        val direct = handle.usbDirect || (usbDirectPreferred && usbController.hasOpenSession())
        val rate = currentDetail?.sampleRate?.takeIf { it > 0 } ?: cachedAudioFormatU?.rate ?: 0
        BackendPolicies.crossfadeBlockedReason(direct, rate, durationMs.toLong())?.let {
            throw ForeignCallErrorU.Failed(it)
        }
        val durMs = durationMs.toLong()
        fadeAborted = false
        pendingAbortReason = null
        var failure: String? = "crossfade could not start"
        val ran = onMainSync { failure = if (startFadeOnMain(next, durMs)) null else failure }
        if (!ran) throw ForeignCallErrorU.Failed("main thread unavailable for crossfade")
        failure?.let { throw ForeignCallErrorU.Failed(it) }
        return UnitU()
    }

    // EngineSpare-only surface: caps report BackendDriven, so the engine never calls these
    // (it must not step or complete a backend-driven fade). Safe defaults if it ever does.
    override fun stepCrossfade(baseVol: Double): FadeStepU = FadeStepU.INACTIVE

    override fun completeCrossfade(baseVol: Double, muted: Boolean): CrossfadeSwapU? = null

    override fun cancelCrossfade(restoreVol: Double, muted: Boolean) {
        // Synchronous abort flag first (a queued commit can still stand down), then the
        // main-thread cleanup in FIFO order with the calls around it.
        fadeAborted = true
        lastEngineVolume = restoreVol.toFloat().coerceIn(0f, 1f)
        isMuted = muted
        main.post {
            // Engine-initiated cancel: the engine already knows, so a pending user-seek/
            // reload abort reason is discharged here rather than emitted twice.
            pendingAbortReason = null
            cancelFadeOnMain()
        }
    }



    override fun tick() = Unit

    override fun shutdown() {
        released = true
        fadeAborted = true
        loadSeq.incrementAndGet()
        pendingSeekMs = null
        pendingPausedOverride = null
        started = false
        main.removeCallbacks(pollRunnable)
        main.removeCallbacks(fadeTicker)
        main.removeCallbacks(spareStall)
        main.removeCallbacks(spareIdleRelease)
        videoOutput.reset()
        streamPreloader.shutdown()
        main.post {
            routeWatcher.stop()
            keepAlive.release()
            usbController.release()
            releaseSpareOnMain()
            handle.exo.clearVideoSurface()
            handle.exo.release()
        }
    }

    override fun supportsVideo(): Boolean = videoOutput.supportsVideo()

    override fun enableVideo(maxHeight: UInt): Boolean {
        if (released) return false
        videoOutput.enable(maxHeight.toInt())
        return true
    }

    override fun disableVideo() {
        videoOutput.disable()
    }

    /** Called by [AndroidVideoTextureChannel] (thread-safe; attaches on the main thread). */
    fun setVideoSurface(surface: Surface?) {
        videoOutput.setSurface(surface)
    }

    internal fun postToMain(block: () -> Unit) {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            block()
        } else {
            main.post(block)
        }
    }

    /**
     * Re-attaches the active video surface to a swapped/committed player and toggles
     * `C.TRACK_TYPE_VIDEO` accordingly so hidden/backgrounded players do not fetch or
     * hardware-decode video into a placeholder surface (main thread).
     */
    internal fun attachVideoSurfaceToHandleOnMain(target: PlayerHandle) {
        val surface = videoOutput.surface
        val active = videoOutput.enabled && surface != null
        val params = target.exo.trackSelectionParameters
        if (active) {
            target.exo.setVideoSurface(surface)
            if (params.disabledTrackTypes.contains(C.TRACK_TYPE_VIDEO)) {
                target.exo.trackSelectionParameters = params
                    .buildUpon()
                    .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, false)
                    .build()
            }
        } else {
            if (!params.disabledTrackTypes.contains(C.TRACK_TYPE_VIDEO)) {
                target.exo.trackSelectionParameters = params
                    .buildUpon()
                    .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, true)
                    .build()
            }
            target.exo.clearVideoSurface()
        }
    }

    // ----------------------------------------------------------------------------------
    // EngineEventSink (engine -> session player state)
    // ----------------------------------------------------------------------------------

    override fun onSnapshot(snapshot: SnapshotU) {
        cachedSnapshot = snapshot
        main.post { notifySessionStateIfChangedOnMain() }
    }

    override fun onEngineStopped() {
        cachedSnapshot = null
        main.post { notifySessionStateIfChangedOnMain() }
    }

    internal fun currentSessionProjectionOnMain(): SessionStateProjection =
        SessionStateProjection.from(
            snapshot = cachedSnapshot,
            usbDirect = handle.usbDirect,
            usbVolume = usbVolumeState,
        )

    private fun notifySessionStateIfChangedOnMain() {
        val listener = onStateChanged
        if (listener == null) {
            lastSessionProjection = null
            return
        }
        val current = currentSessionProjectionOnMain()
        if (current == lastSessionProjection) return
        lastSessionProjection = current
        listener()
    }

    // ----------------------------------------------------------------------------------
    // AzurosePlayerHooks (session player -> engine)
    // ----------------------------------------------------------------------------------

    override fun snapshot(): SnapshotU? = cachedSnapshot

    override fun usbVolume(): UsbHardwareVolumeDto? =
        if (handle.usbDirect) usbVolumeState else null

    override fun skipNext() = sendSafely(EngineCommandU.NEXT)

    override fun skipPrevious() = sendSafely(EngineCommandU.PREVIOUS)

    override fun stepPrevious() = sendSafely(EngineCommandU.PREVIOUS)

    override fun resumeEngine() = sendSafely(EngineCommandU.TOGGLE_PLAY_PAUSE)

    override fun onUserSeek() {
        // A session-player seek bypasses the engine's SeekSeconds (which cancels fades
        // itself): cancel locally and inform the engine, exactly like a failed fade, so
        // its fade state clears and gapless re-arms (legacy `coordinator.onUserSeek()`).
        if (!fadeInProgress) return
        fadeAborted = true
        pendingAbortReason = "seek"
        main.post {
            if (fadeActiveMain) {
                abandonFadeOnMain("seek")
            } else {
                pendingAbortReason = null // the ticker/ended path already reported (or engine cancelled)
            }
        }
    }

    override fun setRepeat(mode: Int) {
        val target = when (mode) {
            Player.REPEAT_MODE_ALL -> "all"
            Player.REPEAT_MODE_ONE -> "one"
            else -> "off"
        }
        var current = cachedSnapshot?.repeatMode ?: return
        // The engine exposes only CycleRepeat: walk off->all->one->off to the target.
        repeat(3) {
            if (current == target) return
            sendSafely(EngineCommandU.CYCLE_REPEAT)
            current = BackendPolicies.nextRepeat(current)
        }
    }

    override fun setShuffle(enabled: Boolean) {
        val current = cachedSnapshot ?: return
        if (current.shuffle != enabled) sendSafely(EngineCommandU.TOGGLE_SHUFFLE)
    }

    override fun setUsbHardwareVolume(normalized: Float): ListenableFuture<*> {
        val target = normalized.coerceIn(0f, 1f)
        return try {
            Futures.submit(Callable {
                usbController.setHardwareVolume(target)
                null
            }, usbController.usbControl)
        } catch (_: RejectedExecutionException) {
            Futures.immediateFuture<Any?>(null)
        }
    }

    override fun stepUsbHardwareVolume(delta: Float): ListenableFuture<*> {
        val current = usbVolumeState?.normalized ?: 0.5f
        return setUsbHardwareVolume(current + delta)
    }

    // ----------------------------------------------------------------------------------
    // Settings / USB session upkeep (called by the service on applySettings)
    // ----------------------------------------------------------------------------------

    /**
     * Applies a fresh settings read (service start + REFRESH_FX). The DSP chain itself
     * arrives authoritatively through `setDsp`; here we take the device-local USB policy
     * (warmup, DSD routing, keep-alive) that only the service side knows.
     */
    fun applySettings(newSettings: SettingsU) {
        settings = newSettings
        // Only arm Direct intent here; a stale read must never clear it. Leaving Direct is
        // an explicit live shared switch handled by selectOutput().
        usbDirectPreferred = BackendPolicies.settingsDirectPreference(usbDirectPreferred, newSettings.audioDevice)
        applyUsbSettings()
        if (handle.usbDirect) applyDsp(lastDspChain)
        // Settings may load after the engine's initial output selection (or the user may
        // have granted USB permission later): retry opening a wanted Direct USB session.
        if (usbDirectPreferred && !handle.usbDirect) submitUsb { resyncUsbSession() }
    }

    /** Explicit USB permission prompt (custom session command). */
    fun requestUsbPermission() {
        submitUsb { usbController.requestPermissionNow() }
    }

    /** The ExoPlayer the session wrapper should expose right now. */
    fun currentPlayer(): Player = handle.exo

    /** The enriched detail of the item last applied by `load` (for playback resumption). */
    fun currentTrackDetail(): uniffi.azurose_bridge.TrackDetailU? = currentDetail


    /** Swaps the live handle, carrying the whole window/position/play state across. */
    internal fun swapHandle(
        newHandle: PlayerHandle,
        carryWindow: Boolean = true,
        playWhenReadyOverride: Boolean? = null,
    ) {
        if (fadeActiveMain) abandonFadeOnMain("output changed")
        val old = handle
        val items = if (carryWindow) {
            List(old.exo.mediaItemCount) { old.exo.getMediaItemAt(it) }
        } else {
            emptyList()
        }
        val sources = mediaSources.sourcesFor(items)
        val index = if (items.isEmpty()) {
            0
        } else {
            old.exo.currentMediaItemIndex.coerceIn(0, items.lastIndex)
        }
        val position = if (carryWindow) old.exo.currentPosition else 0L
        val wasPlaying = playWhenReadyOverride ?: old.exo.playWhenReady
        handle = newHandle
        newHandle.exo.addListener(playerListener)
        old.exo.removeListener(playerListener)
        lastDspChain?.let { applyDspTo(newHandle, it) }
        applyReplayGainForCurrent()
        if (sources.isNotEmpty()) {
            newHandle.exo.setMediaSources(sources, index, position.coerceAtLeast(0))
            // Synchronous on `main` before prepare/play, so a swapped-in player never
            // sounds at its default volume (see `applyLoad`).
            if (!newHandle.usbDirect) newHandle.exo.volume = effectiveVolume()
            newHandle.exo.prepare()
        }
        newHandle.exo.playWhenReady = wasPlaying
        // Both swapped-in players are built with handlesAudioFocus=false; take focus on the
        // incoming one before the outgoing player abandons it (legacy `swapIn`), so the old
        // focus request cannot pause the new primary.
        newHandle.exo.setAudioAttributes(PlayerFactory.MUSIC, true)
        old.exo.setAudioAttributes(PlayerFactory.MUSIC, false)
        old.exo.playWhenReady = false
        old.exo.stop()
        if (newHandle.usbDirect) {
            releaseSpareOnMain()
        }
        old.exo.clearVideoSurface()
        attachVideoSurfaceToHandleOnMain(newHandle)
        syncPollLoopOnMain()
        syncUsbKeepAliveOnMain()
        onPlayerSwapped?.invoke(newHandle.exo)
        notifySessionStateIfChangedOnMain()
        old.exo.release()
        applyVolumeToCurrentPlayer()
    }

    /** Runs `block` on the main thread, waiting (bounded) when called off it. */
    internal fun onMainSync(block: () -> Unit): Boolean {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            block()
            return true
        }
        val latch = CountDownLatch(1)
        main.post {
            try {
                block()
            } finally {
                latch.countDown()
            }
        }
        return runCatching { latch.await(3, TimeUnit.SECONDS) }.getOrDefault(false)
    }

    internal fun applyDsp(chain: DspChainU?) {
        if (released) return
        applyDspTo(handle, chain)
        // Recompute ReplayGain immediately when the DSP chain arrives or changes live
        // (fixes mode toggles taking no effect until the next track, and the startup race
        // where `load` ran before `setDsp`). Use the passed `chain` rather than reading
        // `lastDspChain` again so queued updates never race each other.
        val mode = chain?.replayGainMode ?: "no"
        currentGainDb = gainDbFor(currentItemGain, currentDetail, mode)
        pendingNextGainDb = pendingNextItem?.let { gainDbFor(it.gain, pendingNextDetail, mode) }
        if (fadeActiveMain) {
            fadeNextGainDb = fadeNextItem?.let { gainDbFor(it.gain, fadeNextDetail, mode) }
            spareHandle?.let { spare ->
                spare.replayGain.gain = BackendPolicies.replayGainStage(
                    direct = spare.usbDirect,
                    hardwareVolume = false,
                    gainDb = fadeNextGainDb,
                ).processorBoost
            }
        }
        applyReplayGainForCurrent()
    }

    internal fun applyDspTo(target: PlayerHandle, chain: DspChainU?) {
        // Direct USB bit-perfect: the sink has no processors attached; keep its handles
        // explicitly disabled as well so a stale config can never leak in on a future swap.
        if (target.usbDirect) {
            target.parametricEq.setConfig(PeqConfig())
            return
        }
        val peq = chain?.peq
        target.parametricEq.setConfig(
            PeqConfig(
                enabled = peq != null,
                effectivePreampDb = peq?.preampDb ?: 0.0,
                bands = peq?.bands ?: emptyList(),
            ),
        )
    }

    /** Recomputes the per-track gain from the last DSP chain + current item tags (main). */
    private fun applyReplayGain(item: MediaItemU, detail: uniffi.azurose_bridge.TrackDetailU?) {
        currentItemGain = item.gain
        currentGainDb = gainDbFor(item.gain, detail)
        applyReplayGainForCurrent()
    }

    /** The peak-limited ReplayGain offset under [mode] (null = untagged/off). */
    internal fun gainDbFor(
        itemGain: ReplayGainTagsU?,
        detail: uniffi.azurose_bridge.TrackDetailU?,
        mode: String = lastDspChain?.replayGainMode ?: "no",
    ): Double? = BackendPolicies.gainDbForMode(
        mode = mode,
        itemGain = itemGain,
        detail = detail,
    )

    private fun applyReplayGainForCurrent() {
        // Legacy split (see ReplayGainAudioProcessor): boosts go through the processor,
        // attenuation through player volume at the track boundary. On direct USB both stay
        // bypassed: the DAC Feature Unit carries the gain offset when it has hardware volume,
        // otherwise ReplayGain is skipped rather than touching PCM/DSD samples.
        val stage = BackendPolicies.replayGainStage(
            direct = handle.usbDirect,
            hardwareVolume = usbController.hasHardwareVolume(),
            gainDb = currentGainDb,
        )
        handle.replayGain.gain = stage.processorBoost
        if (handle.usbDirect) {
            handle.exo.volume = 1f
            stage.hardwareReplayGainDb?.let(::queueUsbReplayGain)
        } else {
            applyVolumeToCurrentPlayer()
        }
    }

    /** Coalesces DAC Feature Unit ReplayGain writes onto the serial USB executor. */
    private fun queueUsbReplayGain(gainDb: Float) {
        val start = synchronized(usbRgLock) {
            usbRgPendingDb = gainDb
            if (usbRgDraining) {
                false
            } else {
                usbRgDraining = true
                true
            }
        }
        if (!start) return
        submitUsb {
            try {
                while (true) {
                    val next = synchronized(usbRgLock) {
                        val pending = usbRgPendingDb
                        usbRgPendingDb = null
                        if (pending == null) usbRgDraining = false
                        pending
                    } ?: return@submitUsb
                    usbController.setReplayGainDb(next)
                }
            } catch (e: Exception) {
                Log.w(TAG, "setReplayGainDb failed: ${e.message}")
                synchronized(usbRgLock) { usbRgDraining = false }
            }
        }
    }

    /** Runs a blocking USB driver/controller operation on its serial executor. */
    internal fun submitUsb(task: () -> Unit) {
        try {
            usbController.usbControl.execute(task)
        } catch (_: RejectedExecutionException) {
            task()
        }
    }

    internal fun effectiveVolume(): Float =
        BackendPolicies.scaledVolume(lastEngineVolume, currentGainDb, isMuted)

    private fun applyVolumeToCurrentPlayer() {
        // ExoPlayer volume must be set on its application thread; callers include engine
        // threads (setVolume), so always hop. The assignment is idempotent.
        main.post {
            if (handle.usbDirect) return@post // bit-perfect path: the sink never scales samples
            if (fadeActiveMain) return@post // the fade curve owns both volumes until it ends
            handle.exo.volume = effectiveVolume()
        }
    }

    /**
     * Builds the Media3 item for [item], preserving the stream URLs from the engine instead of
     * the metadata-only `playUri` for network tracks. `StreamWithVideo` carries both adaptive
     * URLs in its tag so [PlaybackMediaSources] builds the merged video+audio source.
     */
    internal fun mediaItemFor(
        item: MediaItemU,
        detail: uniffi.azurose_bridge.TrackDetailU?,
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

    private fun bareMediaItem(item: MediaItemU): Media3MediaItem {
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

    internal fun currentOutputStatus(): OutputStatusU {
        val direct = handle.usbDirect
        val spec = if (direct) usbController.activeStreamSpec() else null
        val sourceRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
        val verdict = BackendPolicies.bitPerfectVerdictFor(
            direct = direct,
            specActive = spec != null,
            dsd = (spec?.dsdRate ?: 0u) > 0u,
            // `bitsPerSample == 0` is a lossy/unknown source (a lossy decode is never
            // bit-perfect), and a wire bit depth below the source depth truncates samples.
            lossy = spec != null && currentBits == 0,
            bitDepthTruncated = spec != null && currentBits > 0 && spec.bitResolution.toInt() < currentBits,
            dsdToPcm = spec != null && spec.dsdRate == 0u &&
                (currentIsDsd || Dsd.isDsdRate(sourceRate)),
        )
        return OutputStatusU(
            directActive = direct,
            bitPerfectKind = verdict.kind,
            bitPerfectText = verdict.text,
            bitPerfectReasons = verdict.reasons,
            volumeHint = if (direct) {
                if (usbController.hasHardwareVolume()) "Hardware volume on the DAC" else "Samples stay at 100%"
            } else {
                ""
            },
            mixerControl = null,
            bridgeNodeId = null,
            input = cachedAudioFormatU,
            output = outputFormatU(spec),
        )
    }

    /** The output side of the audio path: the USB stream spec when direct, else unknown (null). */
    private fun outputFormatU(spec: uniffi.azurose_bridge.UsbStreamSpecDto?): AudioFormatInfoU? {
        if (!handle.usbDirect) return null
        val s = spec ?: return cachedAudioFormatU
        return AudioFormatInfoU(
            format = if (s.dsdRate > 0u) {
                "DSD (${Dsd.label(s.dsdRate.toInt())}, ${s.dsdTransport?.name ?: "direct"})"
            } else {
                "PCM ${s.bitResolution}-bit (${s.uacVersion})"
            },
            rate = s.sampleRate.toInt(),
            channels = s.channels.toInt(),
        )
    }

    /** What still alters the samples on the shared path (nothing on the bit-perfect path). */
    private fun alterationU(): String? {
        if (handle.usbDirect) return null
        return when {
            lastDspChain?.peq != null -> "EQ"
            currentGainDb != null && currentGainDb != 0.0 -> "ReplayGain"
            else -> null
        }
    }

    internal fun currentStreamInfoU(): StreamInfoU {
        val alteration = alterationU()
        return StreamInfoU(
            input = cachedAudioFormatU,
            output = outputFormatU(if (handle.usbDirect) usbController.activeStreamSpec() else null),
            alteration = alteration,
            bitPerfectReasons = BackendPolicies.sharedPathReasonsU(
                direct = handle.usbDirect,
                peqActive = lastDspChain?.peq != null,
                gainDb = currentGainDb,
            ),
        )
    }

    /** Caches the decoded format (main thread) and optionally reports it to the engine. */
    internal fun cacheAudioFormat(format: Format?, emitEvent: Boolean) {
        if (format == null || format.sampleRate <= 0) return
        val info = AudioFormatInfoU(
            format = format.codecs?.takeIf { it.isNotEmpty() }
                ?: format.sampleMimeType?.removePrefix("audio/")?.uppercase()
                ?: "",
            rate = format.sampleRate,
            channels = format.channelCount,
        )
        if (info == cachedAudioFormatU) return
        cachedAudioFormatU = info
        if (emitEvent) emit(backendEvent("stream_info") { streamInfo = currentStreamInfoU() })
    }

    /**
     * Reloads the current window at the same position (the file was rewritten on disk).
     * Backend-local like the legacy `reloadCurrent`: the engine's queue/current do not move;
     * the re-prepared item reports `file_loaded` again so the engine re-syncs the next slot.
     * Called by the media service ([PlaybackCommands.RELOAD_CURRENT]).
     */
    fun reloadCurrent() {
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

    internal fun describePowerState(): String {
        val pm = appContext.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val screen = if (pm?.isInteractive == true) "screen=on" else "screen=off"
        val saver = if (pm?.isPowerSaveMode == true) "saver=on" else "saver=off"
        return "$screen $saver"
    }

    private fun sendSafely(command: EngineCommandU) {
        try {
            engineSend(command)
        } catch (e: Exception) {
            Log.w(TAG, "engineSend($command) failed: ${e.message}")
        }
    }

    internal fun emit(event: BackendEventU) {
        val target = sink ?: return
        runCatching { target.onEvent(event) }
            .onFailure { Log.w(TAG, "backend event ${event.kind} failed: ${it.message}") }
    }

    internal fun backendEvent(kind: String, block: BackendEventU.() -> Unit = {}): BackendEventU =
        BackendEventU(
            kind = kind,
            positionS = null,
            durationS = null,
            paused = null,
            buffering = null,
            key = null,
            reason = null,
            errorKind = null,
            holders = emptyList(),
            streamInfo = null,
            status = null,
            devices = emptyList(),
            volume = null,
            muted = null,
            swap = null,
        ).apply(block)

    companion object {
        internal const val TAG = "AzuroseBackend"
        const val USB_DIRECT_ID = "usb-direct"

        /** Fade curve step (the engine's own 40 ms crossfade step, legacy `FADE_TICK_MS`). */
        const val FADE_TICK_MS = 40L

        /** How long the incoming player may take to become ready before the fade is abandoned. */
        const val SPARE_READY_TIMEOUT_MS = 3_000L
        const val SPARE_IDLE_TIMEOUT_MS = 10_000L

        /** Default wait for a blocking USB controller operation on an engine worker thread. */
        internal const val USB_CONTROL_TIMEOUT_S = 5L

        @Volatile
        private var instance: AzuroseMobileBackend? = null

        /**
         * The process-wide backend. First call creates the ExoPlayer and must be on the
         * main thread (plugin `onAttachedToEngine` / service `onCreate` both qualify).
         */
        fun getOrCreate(context: Context): AzuroseMobileBackend =
            instance ?: synchronized(this) {
                instance ?: AzuroseMobileBackend(context.applicationContext).also { instance = it }
            }
    }
}
