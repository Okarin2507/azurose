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
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlin.math.pow
import kotlin.math.roundToInt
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
import uniffi.azurose_bridge.BitPerfectKindU
import uniffi.azurose_bridge.BitPerfectReasonU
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
import uniffi.azurose_bridge.UsbDriverException
import uniffi.azurose_bridge.VolumeApplyU
import uniffi.azurose_bridge.engineSend
import uniffi.azurose_bridge.trackById
import dev.okarin.azurose.playback.dsd.Dsd
import dev.okarin.azurose.playback.dsp.PeqConfig
import dev.okarin.azurose.playback.usb.UsbDacController
import dev.okarin.azurose.playback.usb.UsbDirectAudioSink
import dev.okarin.azurose.playback.usb.UsbDsdRoute
import dev.okarin.azurose.playback.usb.UsbKeepAlive
import dev.okarin.azurose.playback.usb.UsbStatus

/** How a USB direct sink failure should fall back to shared output. */
internal enum class UsbStreamFailureKind { Disconnected, UnsupportedRate, BackendFailed }

/** One track format on Direct USB; the rejected-format cache keys on rate and channels. */
internal data class UsbFormatKey(val rate: Int, val channels: Int) {
    companion object {
        /** Normalises unknown channel counts (0/negative) to stereo. */
        fun of(rate: Int, channels: Int): UsbFormatKey =
            UsbFormatKey(rate, channels.takeIf { it > 0 } ?: 2)
    }
}

/** What the main-thread resync/rebuild guard should do for the active track. */
internal enum class UsbReadyAction { UseUsbPlayer, CloseSession }

/** The bit-perfect verdict crossing the bridge: kind, display text and coded reasons. */
internal data class BitPerfectVerdict(
    val kind: BitPerfectKindU,
    val text: String,
    val reasons: List<BitPerfectReasonU>,
)

/** Outcome of swapping a Direct USB handle to the shared player. */
private data class SharedSwapResult(val swapped: Boolean, val wasPlaying: Boolean)

/**
 * Output stages for one track's ReplayGain offset: the processor boost (boosts only), the
 * software volume attenuation (attenuation only), and the DAC Feature Unit dB offset on direct
 * USB. On Direct USB the processors and software volume always stay at unity (bit-perfect
 * bypass); only the hardware gain offset may carry the tag.
 */
internal data class ReplayGainStage(
    val processorBoost: Float,
    val volumeAttenuation: Float,
    val hardwareReplayGainDb: Float?,
)

/**
 * WP10.4: video-output state for the backend. Pure and testable: the backend wires the
 * callbacks to its current ExoPlayer on the main thread. `enable` attaches a surface that is
 * already present; `setSurface` attaches/clears as the Flutter SurfaceProducer comes and goes;
 * `disable` clears the player surface without touching audio.
 */
internal class VideoOutputController<T>(
    private val attach: (T) -> Unit,
    private val detach: () -> Unit,
) {
    @Volatile
    var enabled: Boolean = false
        private set

    @Volatile
    var maxHeight: Int = 0
        private set

    @Volatile
    var surface: T? = null
        private set

    fun supportsVideo(): Boolean = true

    fun enable(maxHeight: Int) {
        this.maxHeight = maxHeight.coerceAtLeast(0)
        enabled = true
        surface?.let(attach)
    }

    fun disable() {
        enabled = false
        detach()
    }

    fun setSurface(surface: T?) {
        this.surface = surface
        if (surface == null) {
            detach()
        } else if (enabled) {
            attach(surface)
        }
    }

    /** Releases the references on shutdown without calling back into a released player. */
    fun reset() {
        enabled = false
        maxHeight = 0
        surface = null
    }
}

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

    private val appContext: Context = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val streamPreloader = GooglevideoPreloadCoordinator(
        cacheDir = File(appContext.cacheDir, "azurose-stream-buf"),
        transportFactory = { GooglevideoDataSource.createDefaultRangeTransport() },
        onWarning = { Log.w(TAG, it) },
    )
    private val factory = PlayerFactory(appContext, streamPreloader)
    private val mediaSources = PlaybackMediaSources(appContext, streamPreloader)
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
    private val io = Executors.newSingleThreadExecutor { r ->
        Thread(r, "azurose-backend-io").apply { isDaemon = true }
    }
    private val usbController = UsbDacController(appContext)
    private val keepAlive = UsbKeepAlive(appContext)

    /**
     * The user wants Direct USB output (the engine selected `usb-direct`). Kept across a
     * missing/unplugged DAC and a startup fallback to shared output (request.live = false), so
     * plugging the DAC back in restores Direct USB; a user switch to a shared output clears it.
     */
    @Volatile
    private var usbDirectPreferred: Boolean = false

    /** Last track format the open/selected DAC rejected; skips retrying Direct for that format. */
    @Volatile
    private var rejectedUsbFormat: UsbFormatKey? = null

    /** Planned USB session close while the main thread is blocked: ignore sink errors it causes. */
    @Volatile
    private var usbTeardownInProgress: Boolean = false

    /** Coalesces ReplayGain dB writes for the DAC Feature Unit (EP0 transfers can take ~1 s). */
    private val usbRgLock = Any()
    private var usbRgPendingDb: Float? = null
    private var usbRgDraining: Boolean = false

    @Volatile
    private var handle: PlayerHandle = factory.create(handlesAudioFocus = true)

    @Volatile
    private var sink: EngineBackendEventSink? = null

    @Volatile
    private var started = false

    @Volatile
    private var cachedSnapshot: SnapshotU? = null

    @Volatile
    private var usbVolumeState: UsbHardwareVolumeDto? = null

    @Volatile
    private var settings: SettingsU? = null

    @Volatile
    private var lastEngineVolume: Float = 1f

    /** Engine mute state, mirrored here so volume/load/swap paths can never unmute. */
    @Volatile
    private var isMuted: Boolean = false

    /** Set by `shutdown`: in-flight loads must not resurrect a released player. */
    @Volatile
    private var released: Boolean = false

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
    private var fadeAborted: Boolean = false

    /** Whether a fade is running, readable from engine/session threads (main owns the truth). */
    @Volatile
    private var fadeInProgress: Boolean = false

    /** Decoded format of the current item, cached on `main` for status reads off-thread. */
    @Volatile
    private var cachedAudioFormatU: AudioFormatInfoU? = null

    /**
     * A fade-abort reason recorded synchronously by a user action (`onUserSeek`, reload)
     * whose `crossfade_failed` must reach the engine even if the fade ticker or the
     * end-of-media path ends the fade first. Consumed exactly once, on `main`.
     */
    @Volatile
    private var pendingAbortReason: String? = null

    private var appliedLoadSeq: Int = 0

    @Volatile
    private var currentBits: Int = 0

    @Volatile
    private var currentIsStream: Boolean = false

    /** True when the current queue item is a DSD track (even if decoded to PCM on this output). */
    @Volatile
    private var currentIsDsd: Boolean = false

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
        if (shouldStartMediaServiceForPlayback(released, mediaServiceAlive)) {
            startMediaService()
        }
    }

    override var onStateChanged: (() -> Unit)? = null

    // Main-thread playback bookkeeping (only touched inside main.post blocks).
    private var lastSessionProjection: SessionStateProjection? = null
    private var currentItemKey: String? = null
    private var fileLoadedKey: String? = null
    private var currentItemGain: ReplayGainTagsU? = null
    private var currentGainDb: Double? = null

    /** Written on `main`, read on wrapper threads (`beginCrossfade`'s DSD check). */
    @Volatile
    private var currentDetail: uniffi.azurose_bridge.TrackDetailU? = null
    @Volatile
    private var lastDspChain: DspChainU? = null
    private var lastPolledPositionMs: Long = -1L
    private var lastEmittedDurationMs: Long = -1L

    // Two-item window bookkeeping (main thread only). `windowNextKey` is the key sitting at
    // `currentIndex + 1` in the timeline; `pendingNext*` is the last `setNext` the engine
    // handed us, kept with the load generation it belongs to and installed (after enrichment)
    // whenever the window can take it.
    private var windowNextKey: String? = null
    private var pendingNextItem: MediaItemU? = null
    private var pendingNextSeq: Int = -1
    private var pendingNextDetail: uniffi.azurose_bridge.TrackDetailU? = null
    private var pendingNextGainDb: Double? = null

    // BackendDriven crossfade state (main thread only; mirrors of the running flag above).
    private var spareHandle: PlayerHandle? = null
    private var fadeActiveMain: Boolean = false
    private var fadeKey: String? = null
    private var fadeNextItem: MediaItemU? = null
    private var fadeNextDetail: uniffi.azurose_bridge.TrackDetailU? = null
    private var fadeNextGainDb: Double? = null
    private var fadeDurationMs: Long = 0L
    private var fadeBeginAtMs: Long = 0L
    private var fadeStartedAtMs: Long = 0L
    private var awaitingSpareReady: Boolean = false
    private var spareItemSet: Boolean = false

    @Volatile
    private var pollIntervalMs: Long = 250L

    private val loadSeq = AtomicInteger(0)
    private val seekGen = AtomicInteger(0)
    private val pauseGen = AtomicInteger(0)

    private val playerListener = object : Player.Listener {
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
    private val spareListener = object : Player.Listener {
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

    private val fadeTicker = object : Runnable {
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
    private val spareIdleRelease = Runnable {
        if (!fadeActiveMain && !released) {
            releaseSpareOnMain()
        }
    }

    /** The incoming track never became ready: play the outgoing one out, no fade (legacy stall). */
    private val spareStall = Runnable {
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

    private fun syncUsbKeepAliveOnMain() {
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
        usbDirectPreferred = nextDirectPreference(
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
        return savedReplacementFor(saved, dacAvailable)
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
            if (!directUsbAllowsTrack(handle.usbDirect, rate) { usbController.supportsTrack(rate, channels) }) {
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
            shouldRetryDirectUsb(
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
    private fun enrichNext(item: MediaItemU, seqAtCall: Int) {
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
    private fun installWindowNextOnMain(item: MediaItemU, detail: uniffi.azurose_bridge.TrackDetailU?) {
        val exo = handle.exo
        if (exo.mediaItemCount == 0) return
        if (detail != null) {
            val rate = detail.sampleRate
            val channels = detail.channels.takeIf { it > 0 } ?: 2
            if (!directUsbAllowsTrack(handle.usbDirect, rate) { usbController.supportsTrack(rate, channels) }) {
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

    private fun clearPendingNext() {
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
        crossfadeBlockedReason(direct, rate, durationMs.toLong())?.let {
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

    /** Sets up the spare player for [next] (main thread). Returns whether the fade started. */
    private fun startFadeOnMain(next: MediaItemU, durMs: Long): Boolean {
        if (released || fadeActiveMain) return false
        if (handle.usbDirect || (usbDirectPreferred && usbController.hasOpenSession())) return false
        main.removeCallbacks(spareIdleRelease)
        val spare = ensureSpareOnMain() ?: return false
        fadeActiveMain = true
        fadeInProgress = true
        fadeKey = next.key
        fadeNextItem = next
        fadeNextDetail = null
        fadeNextGainDb = gainDbFor(next.gain, null)
        fadeDurationMs = durMs
        fadeBeginAtMs = SystemClock.elapsedRealtime()
        awaitingSpareReady = true
        spareItemSet = false
        // Enrich off-main (the detail needs the blocking trackById twin); the spare item is
        // set when it lands, still inside the fade window. A loud failure to enrich falls
        // back to the bare item, never to no fade.
        io.submit {
            val detail = runCatching { trackById(next.key) }.getOrNull()
            main.post {
                if (!fadeActiveMain || fadeKey != next.key || fadeAborted) return@post
                fadeNextDetail = detail
                fadeNextGainDb = gainDbFor(next.gain, detail)
                setSpareItemOnMain(next, detail)
            }
        }
        main.removeCallbacks(spareStall)
        main.postDelayed(spareStall, SPARE_READY_TIMEOUT_MS)
        return true
    }

    private fun ensureSpareOnMain(): PlayerHandle? {
        main.removeCallbacks(spareIdleRelease)
        val existing = spareHandle
        if (existing != null && existing.usbDirect == handle.usbDirect) return existing
        // Wrong output flavour (or none yet): build the spare to match the main player.
        val created = runCatching { factory.create(handlesAudioFocus = false) }.getOrNull() ?: return null
        created.exo.addListener(spareListener)
        existing?.exo?.removeListener(spareListener)
        existing?.exo?.release()
        spareHandle = created
        return created
    }

    private fun setSpareItemOnMain(next: MediaItemU, detail: uniffi.azurose_bridge.TrackDetailU?) {
        if (handle.usbDirect) {
            abandonFadeOnMain("crossfade not available on USB direct output")
            return
        }
        // Engine policy blocks fades while the current track is DSD; defend the incoming
        // track too so a DSD next item can never be decoded/faded on a shared spare.
        val nextRate = detail?.sampleRate ?: 0
        if (nextRate > 0 && Dsd.isDsdRate(nextRate)) {
            abandonFadeOnMain("crossfade not available for DSD")
            return
        }
        val spare = spareHandle ?: return
        val db = fadeNextGainDb ?: 0.0
        spare.replayGain.gain = if (db > 0) Math.pow(10.0, db / 20.0).toFloat() else 1f
        // The spare has its own processors (they cannot be shared between sinks): give it the
        // current PEQ config so the incoming track fades in with the same chain (legacy did
        // the same in `startSpare`).
        applyDspTo(spare, lastDspChain)
        spare.exo.volume = 0f
        spare.exo.setMediaSource(
            mediaSources.sourceFor(mediaItemFor(next, detail)),
            0L,
        )
        spare.exo.prepare()
        spare.exo.playWhenReady = true
        spareItemSet = true
        if (spare.exo.playbackState == Player.STATE_READY && awaitingSpareReady) {
            onSpareReadyOnMain()
        }
    }

    /** The spare is ready: start (re-base) the curve so it still ends with the outgoing track. */
    private fun onSpareReadyOnMain() {
        awaitingSpareReady = false
        main.removeCallbacks(spareStall)
        val waited = (SystemClock.elapsedRealtime() - fadeBeginAtMs).coerceAtLeast(0L)
        fadeDurationMs = (fadeDurationMs - waited).coerceAtLeast(1L)
        fadeStartedAtMs = SystemClock.elapsedRealtime()
        applyFadeGains(0.0)
        main.removeCallbacks(fadeTicker)
        main.post(fadeTicker)
    }

    private fun applyFadeGains(t: Double) {
        val spare = spareHandle ?: return
        val (outVol, inVol) = fadeVolumes(
            t = t,
            engineVolume = lastEngineVolume,
            currentGainDb = currentGainDb,
            nextGainDb = fadeNextGainDb,
            muted = isMuted,
        )
        handle.exo.volume = outVol
        spare.exo.volume = inVol
    }

    /**
     * The fade is over: the spare becomes the main player and the completion is reported
     * (main thread). Returns false without touching playback when there is nothing to commit.
     */
    private fun commitFadeOnMain(): Boolean {
        if (!fadeActiveMain || fadeAborted) return false
        val incoming = spareHandle
        val key = fadeKey
        val nextItem = fadeNextItem
        if (incoming == null || key == null || !spareItemSet) return false
        val positionMs = incoming.exo.currentPosition.coerceAtLeast(0L)
        val durationMs = incoming.exo.duration
        main.removeCallbacks(fadeTicker)
        main.removeCallbacks(spareStall)
        fadeActiveMain = false
        fadeInProgress = false
        awaitingSpareReady = false
        incoming.exo.removeListener(spareListener)
        val outgoing = handle
        handle = incoming
        outgoing.exo.removeListener(playerListener)
        handle.exo.addListener(playerListener)
        // Audio focus moves with the player that is heard: take it on the incoming player
        // before letting the old one go, so abandoning the old focus request cannot pause
        // the new primary (legacy `swapIn`).
        incoming.exo.setAudioAttributes(PlayerFactory.MUSIC, true)
        outgoing.exo.setAudioAttributes(PlayerFactory.MUSIC, false)
        // The outgoing player becomes the spare, silent and empty.
        outgoing.exo.playWhenReady = false
        outgoing.exo.stop()
        outgoing.exo.clearVideoSurface()
        attachVideoSurfaceToHandleOnMain(incoming)
        outgoing.exo.clearMediaItems()
        outgoing.exo.volume = 1f
        outgoing.replayGain.gain = 1f
        outgoing.exo.addListener(spareListener)
        spareHandle = outgoing
        main.removeCallbacks(spareIdleRelease)
        main.postDelayed(spareIdleRelease, SPARE_IDLE_TIMEOUT_MS)
        spareItemSet = false
        currentItemKey = key
        currentDetail = fadeNextDetail
        currentItemGain = nextItem?.gain
        currentBits = nextItem?.bitsPerSample ?: currentBits
        currentGainDb = fadeNextGainDb
        currentIsDsd = fadeNextDetail?.let { Dsd.isDsdRate(it.sampleRate) } ?: false
        currentIsStream = nextItem?.let {
            it.source is MediaSourceU.Stream || it.source is MediaSourceU.StreamWithVideo
        } ?: currentIsStream
        streamPreloader.setCurrentAudioUrl(
            url = (nextItem?.source as? MediaSourceU.Stream)?.url,
            suppressNextPreload = nextItem?.source is MediaSourceU.StreamWithVideo,
        )
        fileLoadedKey = key
        lastPolledPositionMs = -1L
        lastEmittedDurationMs = -1L
        cacheAudioFormat(handle.exo.audioFormat, emitEvent = false)
        // The engine syncs the new current's next itself after the completion lands.
        clearPendingNext()
        windowNextKey = null
        applyDsp(lastDspChain)
        fadeKey = null
        fadeNextItem = null
        fadeNextDetail = null
        fadeNextGainDb = null
        onPlayerSwapped?.invoke(handle.exo)
        lastSessionProjection = currentSessionProjectionOnMain()
        onStateChanged?.invoke()
        emit(
            backendEvent("crossfade_completed") {
                swap = CrossfadeSwapU(
                    key = key,
                    positionS = positionMs / 1000.0,
                    durationS = if (durationMs > 0 && durationMs != C.TIME_UNSET) durationMs / 1000.0 else null,
                    stream = currentStreamInfoU(),
                )
            },
        )
        // A very short incoming track may already have played out during the fade: report
        // its end right after the completion so the engine steps past it instead of
        // leaving an ended player current.
        if (handle.exo.playbackState == Player.STATE_ENDED) {
            emit(backendEvent("ended"))
        }
        return true
    }

    /** Drops the spare, restores the outgoing volume and applies any next recorded mid-fade. */
    private fun cancelFadeOnMain() {
        main.removeCallbacks(fadeTicker)
        main.removeCallbacks(spareStall)
        fadeActiveMain = false
        fadeInProgress = false
        awaitingSpareReady = false
        dropSpareOnMain()
        fadeKey = null
        fadeNextItem = null
        fadeNextDetail = null
        fadeNextGainDb = null
        spareItemSet = false
        if (!handle.usbDirect) handle.exo.volume = effectiveVolume()
        main.post { applyPendingNextOnMain() }
    }

    private fun dropSpareOnMain() {
        val spare = spareHandle ?: return
        spare.exo.playWhenReady = false
        spare.exo.stop()
        spare.exo.clearMediaItems()
        spare.exo.volume = 1f
        spare.replayGain.gain = 1f
        main.removeCallbacks(spareIdleRelease)
        main.postDelayed(spareIdleRelease, SPARE_IDLE_TIMEOUT_MS)
    }

    private fun releaseSpareOnMain() {
        main.removeCallbacks(spareIdleRelease)
        val spare = spareHandle ?: return
        spareHandle = null
        spareItemSet = false
        spare.exo.removeListener(spareListener)
        spare.exo.clearVideoSurface()
        spare.exo.release()
    }

    /** A fade that cannot finish: cancel locally and tell the engine to fall back to gapless. */
    private fun abandonFadeOnMain(reason: String) {
        cancelFadeOnMain()
        pendingAbortReason = null
        emit(backendEvent("crossfade_failed") { this.reason = reason })
    }

    /** Installs a next recorded while a fade was running (main, after the abort landed). */
    private fun applyPendingNextOnMain() {
        if (released || fadeActiveMain) return
        val item = pendingNextItem ?: return
        if (appliedLoadSeq != pendingNextSeq) return
        installWindowNextOnMain(
            item,
            pendingNextDetail ?: run {
                // No enrichment landed during the fade: install bare now (the enrichment
                // runnable, when it lands, replaces the window item in place).
                enrichNext(item, pendingNextSeq)
                null
            },
        )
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

    private fun postToMain(block: () -> Unit) {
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
    private fun attachVideoSurfaceToHandleOnMain(target: PlayerHandle) {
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

    private fun currentSessionProjectionOnMain(): SessionStateProjection =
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
            current = nextRepeat(current)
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
        usbDirectPreferred = settingsDirectPreference(usbDirectPreferred, newSettings.audioDevice)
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

    private fun applyUsbSettings() {
        val s = settings ?: return
        usbController.setWarmupMs(s.androidUsbWarmupMs.toInt())
        val newMode = when (s.androidUsbDsdMode) {
            "native" -> dev.okarin.azurose.playback.usb.UsbDsdMode.NATIVE
            "dop" -> dev.okarin.azurose.playback.usb.UsbDsdMode.DOP
            "pcm" -> dev.okarin.azurose.playback.usb.UsbDsdMode.PCM
            else -> dev.okarin.azurose.playback.usb.UsbDsdMode.AUTO
        }
        val modeChanged = usbController.dsdMode != newMode
        if (modeChanged) rejectedUsbFormat = null
        usbController.dsdMode = newMode
        if (handle.usbDirect) {
            postToMain { syncUsbKeepAliveOnMain() }
            // The route decides which renderer/sink config a DSD track needs: re-prepare
            // the current DSD track when the mode changes (legacy rebuilt the primary).
            if (modeChanged && isCurrentTrackDsd()) {
                main.post { if (!released && handle.usbDirect && isCurrentTrackDsd()) rebuildUsbDirectPlayerOnMain() }
            }
        }
    }

    private fun isCurrentTrackDsd(): Boolean =
        Dsd.isDsdRate(currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0)

    private fun resyncUsbSession() {
        // Runs on the USB controller's serial executor. Opens (or recovers) the DAC session
        // after attach / permission grant when the user wants Direct USB; swaps the live
        // player to the USB sink once the session is ready.
        if (released) return
        if (!usbDirectPreferred) {
            if (usbController.hasOpenSession()) {
                if (handle.usbDirect) {
                    markUsbTeardownIfLive(ensureSharedPlayer(), "USB preference change")
                    main.post { if (!released) emitStatusNow() }
                }
                closeUsbSessionResettingReplayGain(reconnectKernel = true)
            }
            return
        }
        val rate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
        val channels = currentDetail?.channels?.takeIf { it > 0 }
            ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
            ?: 2
        if (!handle.usbDirect && rate > 0 && UsbFormatKey.of(rate, channels) == rejectedUsbFormat) return
        val wasDirect = handle.usbDirect
        val st = runCatching {
            usbController.sync(
                enabled = true,
                trackSampleRate = rate,
                trackChannels = channels,
                autoRequestPermission = true,
                close = ::closeUsbForSessionChange,
            )
        }.getOrNull()
        if (st is UsbStatus.UnsupportedRate) {
            rejectedUsbFormat = UsbFormatKey.of(st.trackRate, channels)
        }
        if (st is UsbStatus.Ready || st is UsbStatus.Active) {
            rejectedUsbFormat = null
            main.post {
                if (released || !usbDirectPreferred) return@post
                if (!usbController.hasOpenSession()) return@post
                // The track may have changed while the sync ran on the USB executor: check
                // the active track's exact (rate, channels) before starting the USB player.
                val activeRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
                val activeChannels = currentDetail?.channels?.takeIf { it > 0 }
                    ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
                    ?: 2
                when (
                    usbReadyAction(activeRate, activeChannels) { r, c ->
                        usbController.supportsTrack(r, c)
                    }
                ) {
                    UsbReadyAction.UseUsbPlayer -> {
                        ensureUsbPlayer()
                        emitStatusNow()
                    }
                    UsbReadyAction.CloseSession -> {
                        if (activeRate > 0) {
                            rejectedUsbFormat = UsbFormatKey.of(activeRate, activeChannels)
                        }
                        Log.w(
                            TAG,
                            "USB DAC cannot play ${activeRate}Hz/${activeChannels}ch; closing session",
                        )
                        if (handle.usbDirect) {
                            fallbackFromUsb(
                                closeSession = true,
                                reconnectKernel = true,
                                notifyEngine = false,
                                reason = "unsupported track format",
                            )
                        } else {
                            submitUsb { closeUsbSessionResettingReplayGain(reconnectKernel = true) }
                            emitStatusNow()
                        }
                    }
                }
            }
        } else if (wasDirect && !handle.usbDirect) {
            // sync's close callback released the USB player (device vanished or format
            // unsupported): report the fallback so the engine's direct status is cleared.
            main.post { if (!released) emitStatusNow() }
        } else if (handle.usbDirect && !usbController.hasOpenSession()) {
            main.post {
                if (!released && handle.usbDirect && !usbController.hasOpenSession()) {
                    fallbackFromUsb(
                        closeSession = false,
                        reconnectKernel = true,
                        notifyEngine = false,
                        reason = "USB session unavailable",
                    )
                }
            }
        }
    }

    /**
     * Runs the USB session sync on the controller's serial executor (which owns every claim,
     * close, detach and EP0 volume transfer) and waits briefly for its result. Used by
     * `selectOutput`, which is called on an engine worker thread, never by `resyncUsbSession`
     * (which already runs on that executor).
     */
    private fun syncUsbOffMain(
        trackRate: Int,
        trackChannels: Int,
        autoRequestPermission: Boolean,
    ): UsbStatus? {
        val task = Callable {
            runCatching {
                usbController.sync(
                    enabled = true,
                    trackSampleRate = trackRate,
                    trackChannels = trackChannels,
                    autoRequestPermission = autoRequestPermission,
                    close = ::closeUsbForSessionChange,
                )
            }.getOrNull()
        }
        return onUsbControlSync(task)
    }

    /** Runs [task] on the serial USB executor and waits briefly for its result. */
    private fun <T> onUsbControlSync(task: Callable<T>): T? = try {
        usbController.usbControl.submit(task).get(USB_CONTROL_TIMEOUT_S, TimeUnit.SECONDS)
    } catch (_: RejectedExecutionException) {
        runCatching { task.call() }.getOrNull()
    } catch (_: Exception) {
        null
    }

    /**
     * Closes the USB session after releasing any USB player streaming through it (legacy
     * closeUsbFirst ordering): the sink stops writing before the driver and kernel reattach.
     */
    private fun closeUsbForSessionChange(reconnectKernel: Boolean) {
        if (handle.usbDirect) {
            markUsbTeardownIfLive(ensureSharedPlayer(), "USB session change")
        }
        closeUsbSessionResettingReplayGain(reconnectKernel)
    }

    /**
     * If the shared-player swap timed out while the USB handle is still live, log and mark
     * the close as planned teardown so a late sink error does not race a second fallback.
     * The swap block queued by `onMainSync` still runs before the posted clear.
     */
    private fun markUsbTeardownIfLive(swapped: Boolean, context: String) {
        if (swapped || !handle.usbDirect) return
        Log.w(TAG, "$context: shared player swap timed out; marking USB teardown before close")
        usbTeardownInProgress = true
        main.post { usbTeardownInProgress = false }
    }

    /** Closes the open USB session, resetting the DAC ReplayGain offset first when it applies. */
    private fun closeUsbSessionResettingReplayGain(reconnectKernel: Boolean) {
        if (shouldResetUsbReplayGainBeforeClose(reconnectKernel, usbController.hasHardwareVolume())) {
            runCatching { usbController.setReplayGainDb(0f) }
                .onFailure { Log.w(TAG, "USB ReplayGain reset before close failed: ${it.message}") }
        }
        usbController.closeSession(reconnectKernel)
    }

    /** Waits briefly on the USB executor for a close to release the DAC and reattach the kernel. */
    private fun waitForUsbClose(reconnectKernel: Boolean) {
        val task = Callable { closeUsbSessionResettingReplayGain(reconnectKernel) }
        val done = try {
            usbController.usbControl.submit(task).get(USB_CONTROL_TIMEOUT_S, TimeUnit.SECONDS)
            true
        } catch (_: RejectedExecutionException) {
            runCatching { task.call() }.isSuccess
        } catch (_: Exception) {
            false
        }
        if (!done) Log.w(TAG, "USB session close did not finish in time")
    }

    private fun onUsbDetachedWhileActive() {
        if (!handle.usbDirect) return
        Log.i(TAG, "USB DAC detached while direct; falling back to shared output")
        fallbackFromUsb(
            closeSession = usbController.hasOpenSession(),
            reconnectKernel = true,
            notifyEngine = true,
            reason = "USB DAC detached",
        )
    }

    /**
     * Leaves Direct USB cleanly: swaps to the shared player, releases the DAC session (and
     * its exclusive claim) on the USB executor, then reports the shared status to the engine;
     * optional `output` error lets the engine retry/reload on the shared path.
     */
    private fun fallbackFromUsb(
        closeSession: Boolean,
        reconnectKernel: Boolean,
        notifyEngine: Boolean,
        reason: String,
        carryWindow: Boolean = true,
    ) {
        if (released) return
        if (handle.usbDirect) {
            markUsbTeardownIfLive(ensureSharedPlayer(carryWindow = carryWindow), "USB fallback")
        }
        if (closeSession) submitUsb { closeUsbSessionResettingReplayGain(reconnectKernel) }
        emitStatusNow()
        if (notifyEngine) {
            emit(
                backendEvent("error") {
                    key = currentItemKey
                    this.reason = reason
                    errorKind = "output"
                },
            )
        }
    }

    private fun emitStatusNow() {
        emit(backendEvent("status") { status = currentOutputStatus() })
        onStateChanged?.invoke()
    }

    private fun dacPresent(): Boolean {
        if (usbController.hasOpenSession()) return true
        // Cheap descriptor probe only; a full session open (EP0 work) is selectOutput's
        // job on its worker thread.
        val manager = appContext.getSystemService(Context.USB_SERVICE) as? android.hardware.usb.UsbManager
            ?: return false
        return dev.okarin.azurose.playback.usb.selectAudioDacDevice(manager.deviceList.values) != null
    }

    // ----------------------------------------------------------------------------------
    // Player/handle management (main thread)
    // ----------------------------------------------------------------------------------

    private fun ensureUsbPlayer() {
        if (handle.usbDirect) return
        val swapped = onMainSync {
            swapHandle(createUsbHandle())
            syncUsbKeepAliveOnMain()
        }
        if (!swapped) Log.w(TAG, "USB player swap did not run on the main thread in time")
    }

    private fun ensureSharedPlayer(carryWindow: Boolean = true): Boolean {
        val result = swapToShared(carryWindow = carryWindow)
        if (!result.swapped) Log.w(TAG, "shared player swap did not run on the main thread in time")
        return result.swapped
    }

    /**
     * Swaps a Direct USB handle to the shared player. With [deferPlaybackUntil] the shared player
     * is prepared with playback held while `deferPlaybackUntil.get()` is `false`, until the caller
     * releases the DAC, flips the flag, and calls [resumeSharedPlayback] — system output must not
     * start on a still-detached USB DAC, and if the main-thread swap runs late after a timeout the
     * flipped flag avoids leaving playback silently paused.
     */
    private fun swapToShared(
        carryWindow: Boolean = true,
        deferPlaybackUntil: AtomicBoolean? = null,
    ): SharedSwapResult {
        if (!handle.usbDirect) return SharedSwapResult(swapped = true, wasPlaying = false)
        var wasPlaying = false
        var swapped = false
        val ran = onMainSync {
            val old = handle
            if (old.usbDirect) {
                wasPlaying = old.exo.playWhenReady
                val deferNow = deferPlaybackUntil != null && !deferPlaybackUntil.get()
                swapHandle(
                    factory.create(handlesAudioFocus = false),
                    carryWindow = carryWindow,
                    playWhenReadyOverride = if (deferNow) false else null,
                )
                keepAlive.stop()
                swapped = true
            }
        }
        if (!ran) return SharedSwapResult(swapped = false, wasPlaying = false)
        return SharedSwapResult(
            swapped = swapped || !handle.usbDirect,
            wasPlaying = deferPlaybackUntil != null && wasPlaying,
        )
    }

    private fun resumeSharedPlayback() {
        val resumed = onMainSync {
            if (!handle.usbDirect) handle.exo.playWhenReady = true
        }
        if (!resumed) Log.w(TAG, "shared playback did not resume on the main thread in time")
    }

    /** Rebuilds the USB direct player (main), e.g. after the DSD routing mode changed. */
    private fun rebuildUsbDirectPlayerOnMain() {
        if (released || !handle.usbDirect) return
        val rate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
        val channels = currentDetail?.channels?.takeIf { it > 0 }
            ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
            ?: 2
        if (
            usbReadyAction(rate, channels) { r, c -> usbController.supportsTrack(r, c) } ==
            UsbReadyAction.CloseSession
        ) {
            Log.w(
                TAG,
                "USB DAC cannot play ${rate}Hz/${channels}ch after DSD mode change; falling back",
            )
            if (rate > 0) rejectedUsbFormat = UsbFormatKey.of(rate, channels)
            fallbackFromUsb(
                closeSession = true,
                reconnectKernel = true,
                notifyEngine = false,
                reason = "unsupported track format",
            )
            return
        }
        usbController.invalidateStreamSpec()
        swapHandle(createUsbHandle())
        syncUsbKeepAliveOnMain()
        // Status is emitted when the rebuilt sink configures its new stream
        // (onStreamConfigured), never with the old route's stale OutputStatusU.
    }

    /** Builds a [UsbDirectAudioSink]-backed player, DSD decimation bound to the DAC's PCM route. */
    private fun createUsbHandle(): PlayerHandle {
        val sink = UsbDirectAudioSink(
            driverProvider = { usbController.activeDriver() },
            sourceBitsProvider = { currentBits },
            powerStateProvider = ::describePowerState,
            dsdRoute = { rate, channels -> usbController.dsdRoute(rate, channels) },
            onStreamConfigured = { spec ->
                usbController.onStreamConfigured(spec)
                main.post {
                    if (!released) {
                        emitStatusNow()
                    }
                }
            },
            onStreamError = { err ->
                Log.e(TAG, "USB stream error", err)
                main.post { onUsbStreamError(err) }
            },
        )
        return factory.create(
            handlesAudioFocus = false,
            usbDirectSink = sink,
            // A DSD track that cannot be sent as native DSD/DoP is decoded to the PCM rate the
            // DAC's own rate table accepts (not the shared-output 176.4 kHz default).
            dsdPcmRate = { rate, channels ->
                (usbController.dsdRoute(rate, channels) as? UsbDsdRoute.Pcm)?.rate ?: 0
            },
        )
    }

    private fun onUsbStreamError(err: Throwable) {
        if (released) return
        if (usbTeardownInProgress) {
            Log.w(TAG, "Ignoring USB sink error during planned session teardown", err)
            return
        }
        if (!handle.usbDirect) return // a released player's sink failing late: not ours anymore
        val kind = classifyUsbStreamFailure(err, usbController.hasOpenSession())
        // Cache the exact failing format before falling back so a later load does not loop
        // reopening the DAC for the same rejected track.
        rejectedFormatForStreamFailure(kind, currentTrackFormatKey())?.let {
            rejectedUsbFormat = it
        }
        Log.e(TAG, "USB direct sink failed ($kind); falling back to shared output", err)
        when (kind) {
            UsbStreamFailureKind.Disconnected -> fallbackFromUsb(
                closeSession = true,
                reconnectKernel = true,
                notifyEngine = true,
                reason = "USB DAC disconnected",
            )
            UsbStreamFailureKind.UnsupportedRate -> fallbackFromUsb(
                closeSession = true,
                reconnectKernel = true,
                // The current track keeps playing from the swapped shared player; no engine
                // retry/reload is needed (the status event clears direct_active instead).
                notifyEngine = false,
                reason = err.message ?: "unsupported USB format",
            )
            UsbStreamFailureKind.BackendFailed -> fallbackFromUsb(
                closeSession = true,
                reconnectKernel = true,
                notifyEngine = true,
                reason = err.message ?: "USB stream error",
            )
        }
    }

    /** The current track's format as cached in the rejected-format cache (from metadata only). */
    private fun currentTrackFormatKey(): UsbFormatKey? {
        val rate = currentDetail?.sampleRate?.takeIf { it > 0 }
            ?: cachedAudioFormatU?.rate?.takeIf { it > 0 }
            ?: return null
        val channels = currentDetail?.channels?.takeIf { it > 0 }
            ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
            ?: 2
        return UsbFormatKey.of(rate, channels)
    }

    /** Swaps the live handle, carrying the whole window/position/play state across. */
    private fun swapHandle(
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
    private fun onMainSync(block: () -> Unit): Boolean {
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

    private fun applyDsp(chain: DspChainU?) {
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
                spare.replayGain.gain = replayGainStage(
                    direct = spare.usbDirect,
                    hardwareVolume = false,
                    gainDb = fadeNextGainDb,
                ).processorBoost
            }
        }
        applyReplayGainForCurrent()
    }

    private fun applyDspTo(target: PlayerHandle, chain: DspChainU?) {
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
    private fun gainDbFor(
        itemGain: ReplayGainTagsU?,
        detail: uniffi.azurose_bridge.TrackDetailU?,
        mode: String = lastDspChain?.replayGainMode ?: "no",
    ): Double? = gainDbForMode(
        mode = mode,
        itemGain = itemGain,
        detail = detail,
    )

    private fun applyReplayGainForCurrent() {
        // Legacy split (see ReplayGainAudioProcessor): boosts go through the processor,
        // attenuation through player volume at the track boundary. On direct USB both stay
        // bypassed: the DAC Feature Unit carries the gain offset when it has hardware volume,
        // otherwise ReplayGain is skipped rather than touching PCM/DSD samples.
        val stage = replayGainStage(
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
    private fun submitUsb(task: () -> Unit) {
        try {
            usbController.usbControl.execute(task)
        } catch (_: RejectedExecutionException) {
            task()
        }
    }

    private fun effectiveVolume(): Float =
        scaledVolume(lastEngineVolume, currentGainDb, isMuted)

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
    private fun mediaItemFor(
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
        fallbackMediaMetadata(item.key, cachedSnapshot)?.let(builder::setMediaMetadata)
        return builder.build()
    }

    private fun currentOutputStatus(): OutputStatusU {
        val direct = handle.usbDirect
        val spec = if (direct) usbController.activeStreamSpec() else null
        val sourceRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
        val verdict = bitPerfectVerdictFor(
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

    private fun currentStreamInfoU(): StreamInfoU {
        val alteration = alterationU()
        return StreamInfoU(
            input = cachedAudioFormatU,
            output = outputFormatU(if (handle.usbDirect) usbController.activeStreamSpec() else null),
            alteration = alteration,
            bitPerfectReasons = sharedPathReasonsU(
                direct = handle.usbDirect,
                peqActive = lastDspChain?.peq != null,
                gainDb = currentGainDb,
            ),
        )
    }

    /** Caches the decoded format (main thread) and optionally reports it to the engine. */
    private fun cacheAudioFormat(format: Format?, emitEvent: Boolean) {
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

    private fun describePowerState(): String {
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

    private fun emit(event: BackendEventU) {
        val target = sink ?: return
        runCatching { target.onEvent(event) }
            .onFailure { Log.w(TAG, "backend event ${event.kind} failed: ${it.message}") }
    }

    private fun backendEvent(kind: String, block: BackendEventU.() -> Unit = {}): BackendEventU =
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
        private const val TAG = "AzuroseBackend"
        const val USB_DIRECT_ID = "usb-direct"

        /** Fade curve step (the engine's own 40 ms crossfade step, legacy `FADE_TICK_MS`). */
        const val FADE_TICK_MS = 40L

        /** How long the incoming player may take to become ready before the fade is abandoned. */
        const val SPARE_READY_TIMEOUT_MS = 3_000L
        const val SPARE_IDLE_TIMEOUT_MS = 10_000L

        /** Default wait for a blocking USB controller operation on an engine worker thread. */
        private const val USB_CONTROL_TIMEOUT_S = 5L

        /**
         * The equal-power curve, matching `azurose_core::backend::equal_power_gains` exactly
         * (cos/sin to the cube root, so the two gains keep constant power): `(fadeOut, fadeIn)`
         * for progress [t] at base volume [baseVol]. Pure (unit-testable).
         */
        internal fun equalPowerGains(t: Double, baseVol: Double): Pair<Double, Double> {
            val clampedT = t.coerceIn(0.0, 1.0)
            val base = baseVol.coerceIn(0.0, 1.0)
            val theta = clampedT * (Math.PI / 2.0)
            // Cube root via pow(1/3): the core uses `cbrt`; the difference is far below
            // anything audible (and below the unit tests' tolerance).
            val fadeOut = base * kotlin.math.cos(theta).coerceAtLeast(0.0).pow(1.0 / 3.0)
            val fadeIn = base * kotlin.math.sin(theta).coerceAtLeast(0.0).pow(1.0 / 3.0)
            return fadeOut to fadeIn
        }

        /**
         * Player volumes at fade progress [t]: each side's effective volume (engine volume ×
         * its ReplayGain attenuation, muted = 0) shaped by its equal-power curve. Pure.
         */
        internal fun fadeVolumes(
            t: Double,
            engineVolume: Float,
            currentGainDb: Double?,
            nextGainDb: Double?,
            muted: Boolean,
        ): Pair<Float, Float> {
            val (fadeOut, fadeIn) = equalPowerGains(t, 1.0)
            val out = scaledVolume(engineVolume, currentGainDb, muted) * fadeOut.toFloat()
            val inn = scaledVolume(engineVolume, nextGainDb, muted) * fadeIn.toFloat()
            return out to inn
        }

        /**
         * Whether a new track should try to reopen Direct USB after an earlier fallback: only
         * when the user wants Direct, the player is currently shared, the rate is known, and
         * its exact (rate, channels) format is not the one this DAC just rejected. Pure.
         */
        internal fun shouldRetryDirectUsb(
            preferred: Boolean,
            handleDirect: Boolean,
            trackRate: Int,
            trackChannels: Int,
            rejectedFormat: UsbFormatKey?,
        ): Boolean = preferred && !handleDirect && trackRate > 0 &&
            UsbFormatKey.of(trackRate, trackChannels) != rejectedFormat

        /**
         * Whether a track at [rate] may be prepared on the current output: always on shared,
         * otherwise (Direct USB) only when the rate is known to be supported. Unknown rates
         * (<= 0) defer to the sink's configure error path. Pure (unit-testable).
         */
        internal fun directUsbAllowsTrack(
            direct: Boolean,
            rate: Int,
            supportsTrack: (Int) -> Boolean,
        ): Boolean = !direct || rate <= 0 || supportsTrack(rate)

        /**
         * The main-thread resync/rebuild guard for an open USB session: use the USB player
         * only when the active track's exact (rate, channels) is supported. Pure.
         */
        internal fun usbReadyAction(
            rate: Int,
            channels: Int,
            supportsTrack: (Int, Int) -> Boolean,
        ): UsbReadyAction =
            if (directUsbAllowsTrack(true, rate) { supportsTrack(rate, channels) }) {
                UsbReadyAction.UseUsbPlayer
            } else {
                UsbReadyAction.CloseSession
            }

        /** Records the failing format only for UnsupportedRate sink failures. Pure. */
        internal fun rejectedFormatForStreamFailure(
            kind: UsbStreamFailureKind,
            format: UsbFormatKey?,
        ): UsbFormatKey? = if (kind == UsbStreamFailureKind.UnsupportedRate) format else null

        /** A reconnect-kernel close resets the DAC Feature Unit ReplayGain when it exists. Pure. */
        internal fun shouldResetUsbReplayGainBeforeClose(
            reconnectKernel: Boolean,
            hasHardwareVolume: Boolean,
        ): Boolean = reconnectKernel && hasHardwareVolume

        /**
         * Keeps the user's Direct USB intent across a missing DAC / startup fallback to shared
         * output, while an explicit live switch to a shared output clears it. Pure.
         */
        internal fun nextDirectPreference(previous: Boolean, requestDirect: Boolean, live: Boolean): Boolean =
            when {
                requestDirect -> true
                live -> false
                else -> previous
            }

        /** Settings reads may arm Direct USB intent but never clear it. Pure. */
        internal fun settingsDirectPreference(previous: Boolean, audioDevice: String): Boolean =
            previous || audioDevice == USB_DIRECT_ID

        /**
         * Classifies a [UsbDirectAudioSink] error: a lost session means the DAC disconnected, an
         * explicit UnsupportedRate asks for a demotion to shared output without an engine retry,
         * and anything else is a backend failure. Pure (unit-testable).
         */
        internal fun classifyUsbStreamFailure(err: Throwable, sessionOpen: Boolean): UsbStreamFailureKind =
            when {
                err is UsbDriverException.UnsupportedRate -> UsbStreamFailureKind.UnsupportedRate
                err is UsbDriverException.Disconnected || !sessionOpen -> UsbStreamFailureKind.Disconnected
                else -> UsbStreamFailureKind.BackendFailed
            }

        /**
         * Peak-limited ReplayGain gain in dB (matching Rust `ReplayGain::factor`):
         * clamps corrupt tags to [-40, 24] dB and prevents positive boosts from
         * clipping past 1.0 linear sample peak. Pure.
         */
        internal fun peakLimitedGainDb(gainDb: Double?, peak: Double?): Double? {
            if (gainDb == null || !gainDb.isFinite()) return null
            val clamped = gainDb.coerceIn(-40.0, 24.0)
            val p = peak ?: 0.0
            if (p <= 0.0 || !p.isFinite()) return clamped
            val factor = Math.pow(10.0, clamped / 20.0)
            return if (factor * p > 1.0) -20.0 * kotlin.math.log10(p) else clamped
        }

        /**
         * Selects and peak-limits the ReplayGain tag for [mode] (matching Rust
         * `ReplayGain::factor`): `(gain, peak)` are selected as a pair from
         * [itemGain] first (falling back to [detail]), and `"album"` falls back
         * to the track pair when album gain is absent. Pure.
         */
        internal fun gainDbForMode(
            mode: String,
            itemGain: ReplayGainTagsU?,
            detail: uniffi.azurose_bridge.TrackDetailU?,
        ): Double? {
            val trackPair: Pair<Double?, Double?> = when {
                itemGain?.trackGainDb?.isFinite() == true ->
                    itemGain.trackGainDb to itemGain.trackPeak
                else -> detail?.replayGainTrackDb to detail?.replayGainTrackPeak
            }
            return when (mode) {
                "track" -> peakLimitedGainDb(trackPair.first, trackPair.second)
                "album" -> {
                    val albumPair: Pair<Double?, Double?> = when {
                        itemGain?.albumGainDb?.isFinite() == true ->
                            itemGain.albumGainDb to itemGain.albumPeak
                        detail?.replayGainAlbumDb?.isFinite() == true ->
                            detail.replayGainAlbumDb to detail.replayGainAlbumPeak
                        else -> trackPair
                    }
                    peakLimitedGainDb(albumPair.first, albumPair.second)
                }
                else -> null
            }
        }

        internal fun replayGainStage(
            direct: Boolean,
            hardwareVolume: Boolean,
            gainDb: Double?,
        ): ReplayGainStage {
            if (direct) {
                return ReplayGainStage(
                    processorBoost = 1f,
                    volumeAttenuation = 1f,
                    hardwareReplayGainDb = if (hardwareVolume) (gainDb ?: 0.0).toFloat() else null,
                )
            }
            val db = gainDb ?: 0.0
            val factor = Math.pow(10.0, db / 20.0)
            return ReplayGainStage(
                processorBoost = if (db > 0.0) factor.toFloat() else 1f,
                volumeAttenuation = if (db < 0.0) factor.toFloat() else 1f,
                hardwareReplayGainDb = null,
            )
        }

        /**
         * Why a fade cannot run on the current output/track, or null when it may. Direct USB
         * (bit-perfect) always refuses fades; DSD tracks cannot be overlapped by the PCM spare;
         * non-positive durations are invalid. Pure (unit-testable).
         */
        internal fun crossfadeBlockedReason(direct: Boolean, currentRate: Int, durationMs: Long): String? =
            when {
                direct -> "crossfade not available on USB direct output"
                currentRate > 0 && Dsd.isDsdRate(currentRate) -> "crossfade not available for DSD"
                durationMs <= 0 -> "crossfade duration must be positive"
                else -> null
            }

        /**
         * The bit-perfect verdict for the output status: a direct stream whose USB clock has
         * locked to a spec is bit-perfect (PCM or untouched DSD); direct-but-not-streaming is
         * merely direct; shared output carries no verdict. Pure (unit-testable).
         */
        /**
         * Which saved device string to migrate at startup. Pure (unit-testable): only the
         * legacy `"usb"` spelling migrates (to the current id when a DAC is available, else
         * `auto`); `usb-direct` and everything else return `null` (no rewrite — a refused
         * direct select falls back session-only, preserving the saved setting).
         */
        internal fun savedReplacementFor(saved: String, dacAvailable: Boolean): String? =
            if (saved == "usb") {
                if (dacAvailable) USB_DIRECT_ID else "auto"
            } else {
                null
            }

        internal fun bitPerfectVerdictFor(
            direct: Boolean,
            specActive: Boolean,
            dsd: Boolean,
            lossy: Boolean = false,
            bitDepthTruncated: Boolean = false,
            dsdToPcm: Boolean = false,
        ): BitPerfectVerdict {
            if (!direct) return BitPerfectVerdict(BitPerfectKindU.UNKNOWN, "", emptyList())
            // Native/DoP DSD reaches the DAC as the DSD stream itself: untouched.
            if (specActive && dsd) {
                return BitPerfectVerdict(
                    BitPerfectKindU.PERFECT,
                    "Bit-perfect · USB DAC (DSD)",
                    emptyList(),
                )
            }
            // PCM is perfect only when nothing was lossy-decoded, truncated to the wire
            // bit depth, or converted from DSD along the way.
            if (specActive && !lossy && !bitDepthTruncated && !dsdToPcm) {
                return BitPerfectVerdict(
                    BitPerfectKindU.PERFECT,
                    "Bit-perfect · USB DAC",
                    emptyList(),
                )
            }
            val reasons = buildList {
                if (lossy) add(BitPerfectReasonU.LOSSY_CODEC)
                if (bitDepthTruncated) add(BitPerfectReasonU.BIT_DEPTH_REDUCTION)
                if (dsdToPcm) add(BitPerfectReasonU.RESAMPLING)
            }
            return BitPerfectVerdict(BitPerfectKindU.DIRECT, "USB DAC (direct)", reasons)
        }

        /** Pair-only view kept for existing callers/tests; `bitPerfectVerdictFor` also has reasons. */
        internal fun bitPerfectFor(
            direct: Boolean,
            specActive: Boolean,
            dsd: Boolean,
            lossy: Boolean = false,
            bitDepthTruncated: Boolean = false,
            dsdToPcm: Boolean = false,
        ): Pair<BitPerfectKindU, String> =
            bitPerfectVerdictFor(
                direct = direct,
                specActive = specActive,
                dsd = dsd,
                lossy = lossy,
                bitDepthTruncated = bitDepthTruncated,
                dsdToPcm = dsdToPcm,
            ).let { it.kind to it.text }

        /** Coded reasons matching the shared-path alteration string. Pure. */
        internal fun alterationReasonsU(alteration: String?): List<BitPerfectReasonU> = when (alteration) {
            "EQ" -> listOf(BitPerfectReasonU.EQUALIZER)
            "ReplayGain" -> listOf(BitPerfectReasonU.REPLAY_GAIN)
            else -> emptyList()
        }

        /** Coded reasons for all active DSP alterations on the shared path (empty on direct USB). */
        internal fun sharedPathReasonsU(
            direct: Boolean,
            peqActive: Boolean,
            gainDb: Double?,
        ): List<BitPerfectReasonU> {
            if (direct) return emptyList()
            return buildList {
                if (peqActive) add(BitPerfectReasonU.EQUALIZER)
                if (gainDb != null && gainDb != 0.0) add(BitPerfectReasonU.REPLAY_GAIN)
            }
        }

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

        /**
         * Player volume for an engine volume + track gain + mute state. Pure (unit-testable):
         * muted is always 0, attenuation (negative gain) scales down here, boosts are the
         * ReplayGain processor's job and pass through at the engine volume.
         */
        internal fun scaledVolume(engineVolume: Float, gainDb: Double?, muted: Boolean): Float {
            if (muted) return 0f
            val db = gainDb ?: 0.0
            val attenuation = if (db < 0) Math.pow(10.0, db / 20.0).toFloat() else 1f
            return (engineVolume.coerceIn(0f, 1f) * attenuation).coerceIn(0f, 1f)
        }

        internal fun shouldStartMediaServiceForPlayback(
            released: Boolean,
            mediaServiceAlive: Boolean,
        ): Boolean = !released && !mediaServiceAlive

        internal fun fallbackMediaMetadata(
            itemKey: String,
            snapshot: SnapshotU?,
        ): MediaMetadata? {
            if (snapshot == null || snapshot.currentKey != itemKey) return null
            val title = snapshot.currentTitle.takeIf { it.isNotBlank() } ?: return null
            val builder = MediaMetadata.Builder()
                .setTitle(title)
                .setIsPlayable(true)
                .setIsBrowsable(false)
            if (snapshot.durationS > 0.0 && snapshot.durationS.isFinite()) {
                builder.setDurationMs((snapshot.durationS * 1000.0).toLong())
            }
            return builder.build()
        }

        private fun nextRepeat(current: String): String = when (current) {
            "off" -> "all"
            "all" -> "one"
            else -> "off"
        }
    }
}

/**
 * Projection of the exact engine snapshot and USB-volume fields that [AzurosePlayer.getState]
 * exposes to Media3's `MediaSession`. Comparing this projection before calling
 * `AzurosePlayer.invalidateState()` suppresses redundant session broadcasts when unrelated
 * snapshot fields (position ticks, stream metadata, library counts) change.
 */
internal data class SessionStateProjection(
    val hasSnapshot: Boolean,
    val canNext: Boolean,
    val canPrevious: Boolean,
    val shuffle: Boolean,
    val repeatMode: String,
    val usbVolumeStep: Int?,
) {
    companion object {
        fun from(
            snapshot: SnapshotU?,
            usbDirect: Boolean,
            usbVolume: UsbHardwareVolumeDto?,
        ): SessionStateProjection {
            val step = if (usbDirect && usbVolume != null && usbVolume.normalized.isFinite()) {
                (usbVolume.normalized * AzurosePlayer.USB_VOLUME_STEPS)
                    .roundToInt()
                    .coerceIn(0, AzurosePlayer.USB_VOLUME_STEPS)
            } else {
                null
            }
            return if (snapshot == null) {
                SessionStateProjection(
                    hasSnapshot = false,
                    canNext = false,
                    canPrevious = false,
                    shuffle = false,
                    repeatMode = "",
                    usbVolumeStep = step,
                )
            } else {
                SessionStateProjection(
                    hasSnapshot = true,
                    canNext = snapshot.canNext,
                    canPrevious = snapshot.canPrevious,
                    shuffle = snapshot.shuffle,
                    repeatMode = snapshot.repeatMode,
                    usbVolumeStep = step,
                )
            }
        }
    }
}
