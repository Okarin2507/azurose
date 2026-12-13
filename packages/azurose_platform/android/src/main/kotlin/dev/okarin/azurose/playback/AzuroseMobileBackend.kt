package dev.okarin.azurose.playback

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import androidx.media3.common.C
import androidx.media3.common.MediaItem as Media3MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.io.File
import java.util.concurrent.Callable
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import uniffi.azurose_bridge.BackendCapsU
import uniffi.azurose_bridge.BackendEventU
import uniffi.azurose_bridge.BitPerfectKindU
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
import uniffi.azurose_bridge.SettingsU
import uniffi.azurose_bridge.SnapshotU
import uniffi.azurose_bridge.UnitU
import uniffi.azurose_bridge.UsbHardwareVolumeDto
import uniffi.azurose_bridge.VolumeApplyU
import uniffi.azurose_bridge.engineSend
import uniffi.azurose_bridge.trackById
import dev.okarin.azurose.playback.dsp.PeqConfig
import dev.okarin.azurose.playback.usb.UsbDacController
import dev.okarin.azurose.playback.usb.UsbDirectAudioSink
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
 * Deliberately NOT here (WP6.3, in the engine): `PlaybackCoordinator`'s queue-window
 * reconciliation, the crossfade FSM and gapless-window timing. This backend executes single
 * items (`load`/`setNext` is recorded, crossfade caps report `None` until the engine drives
 * a backend-driven fade), reports what ExoPlayer actually did, and swaps the whole player
 * when the output changes mid-playback.
 */
class AzuroseMobileBackend private constructor(context: Context) :
    MobilePlaybackBackend, EngineEventSink, AzurosePlayerHooks {

    private val appContext: Context = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val factory = PlayerFactory(appContext)
    private val io = Executors.newSingleThreadExecutor { r ->
        Thread(r, "azurose-backend-io").apply { isDaemon = true }
    }
    private val usbIo = Executors.newSingleThreadExecutor { r ->
        Thread(r, "azurose-backend-usb").apply { isDaemon = true }
    }
    private val usbController = UsbDacController(appContext)
    private val keepAlive = UsbKeepAlive(appContext)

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

    private var appliedLoadSeq: Int = 0

    @Volatile
    private var currentBits: Int = 0

    @Volatile
    private var currentIsStream: Boolean = false

    /** Set by the service: point the session wrapper at the swapped-in ExoPlayer. */
    @Volatile
    var onPlayerSwapped: ((Player) -> Unit)? = null

    override var onStateChanged: (() -> Unit)? = null

    // Main-thread playback bookkeeping (only touched inside main.post blocks).
    private var currentItemKey: String? = null
    private var fileLoadedKey: String? = null
    private var pendingNextKey: String? = null
    private var currentGainDb: Double? = null
    private var currentDetail: uniffi.azurose_bridge.TrackDetailU? = null
    private var lastDspChain: DspChainU? = null
    private var lastPolledPositionMs: Long = -1L
    private var lastEmittedDurationMs: Long = -1L

    @Volatile
    private var pollIntervalMs: Long = 250L

    private val loadSeq = AtomicInteger(0)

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
                }
                Player.STATE_BUFFERING -> emit(backendEvent("buffering") { buffering = true })
                Player.STATE_ENDED -> {
                    pendingNextKey = null
                    emit(backendEvent("ended"))
                }
                else -> Unit
            }
        }

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            // STATE_ENDED also flips playWhenReady bookkeeping in ExoPlayer; the engine
            // handles Ended/pause ordering, so report the pause verbatim.
            emit(backendEvent("pause") { paused = !playWhenReady })
        }

        override fun onMediaItemTransition(mediaItem: Media3MediaItem?, reason: Int) {
            // Only a transition into the item the engine handed us via setNext is a gapless
            // advance the engine understands (WP6.2 backend: timeline window is WP6.3).
            val next = pendingNextKey
            if (
                reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO &&
                next != null &&
                mediaItem?.mediaId == next
            ) {
                pendingNextKey = null
                emit(backendEvent("advanced") { key = next })
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            emit(
                backendEvent("error") {
                    key = currentItemKey
                    this.reason = error.message ?: "playback error"
                    errorKind = "playback"
                },
            )
        }
    }

    private val pollRunnable = object : Runnable {
        override fun run() {
            if (!started) return
            val exo = handle.exo
            val state = exo.playbackState
            if (state == Player.STATE_READY || state == Player.STATE_BUFFERING) {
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
            if (pollIntervalMs > 0) main.postDelayed(this, pollIntervalMs)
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
        usbController.onHardwareVolumeChanged = { v ->
            usbVolumeState = v
            main.post { onStateChanged?.invoke() }
        }
        usbController.start(
            onChanged = { io.submit { resyncUsbSession() } },
            onDetachedWhileActive = {
                main.post { onUsbDetachedWhileActive() }
            },
        )
        routeWatcher.start()
    }

    // ----------------------------------------------------------------------------------
    // MobilePlaybackBackend (called from Rust; see the threading contract above)
    // ----------------------------------------------------------------------------------

    override fun caps(): BackendCapsU = BackendCapsU(
        bitPerfect = uniffi.azurose_bridge.BitPerfectU.UNVERIFIED,
        gapless = false,
        crossfade = CrossfadeModeU.NONE,
        peqStage = PeqStageU.BACKEND,
        dsd = DsdModeU.PCM_CONVERT,
        hwVolume = true,
        video = false,
    )

    override fun start(sink: EngineBackendEventSink) {
        this.sink = sink
        started = true
        applyUsbSettings()
        main.removeCallbacks(pollRunnable)
        main.post(pollRunnable)
    }

    override fun isRunning(): Boolean = started

    override fun ensureRunning(): Boolean {
        if (!started) {
            started = true
            main.removeCallbacks(pollRunnable)
            main.post(pollRunnable)
        }
        return true
    }

    override fun selectOutput(request: OutputRequestU): OutputChangeU {
        isMuted = request.muted
        // Our own menu id is "usb-direct"; the engine only marks alsa/hw: ids Direct, so a
        // Shared-mode request carrying our id is still a direct request (see outputs()).
        val direct = request.mode == "direct" || request.id == USB_DIRECT_ID
        lastEngineVolume = request.volume.toFloat().coerceIn(0f, 1f)
        if (!direct) {
            ensureSharedPlayer()
            applyVolumeToCurrentPlayer()
            return OutputChangeU(status = currentOutputStatus(), volume = null, muted = null)
        }
        return when (val st = usbController.sync(
            enabled = true,
            trackSampleRate = 0,
            autoRequestPermission = false,
        )) {
            is UsbStatus.Ready, is UsbStatus.Active -> {
                ensureUsbPlayer()
                if (usbController.hasHardwareVolume()) {
                    usbIo.submit {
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
                // No DAC (anymore): fall back to the shared output and keep playing.
                Log.i(TAG, "USB DAC unavailable ($st); falling back to shared output")
                ensureSharedPlayer()
                applyVolumeToCurrentPlayer()
                OutputChangeU(status = currentOutputStatus(), volume = null, muted = null)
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
        if (saved == USB_DIRECT_ID || saved == "usb") {
            return if (usbController.hasOpenSession() || dacPresent()) USB_DIRECT_ID else "auto"
        }
        return null
    }

    override fun waitForCardFree(): UnitU {
        // Android USB host claiming is ours alone via the session; nothing else to wait for.
        return UnitU()
    }

    override fun load(item: MediaItemU, startMs: ULong, autoplay: Boolean) {
        // A fresh load supersedes any override recorded for the previous item; overrides
        // recorded after this point belong to this load (see applyLoad).
        pendingSeekMs = null
        pendingPausedOverride = null
        inFlightAutoplay = autoplay
        val seq = loadSeq.incrementAndGet()
        currentBits = item.bitsPerSample
        currentIsStream = item.source is MediaSourceU.Stream || item.source is MediaSourceU.StreamWithVideo
        val startPositionMs = startMs.toLong().coerceAtLeast(0)
        // Enrich on IO: the detail (metadata/artwork/replay-gain) needs the blocking
        // trackById twin, which must not run on this (engine) thread.
        io.submit {
            val detail = runCatching { trackById(item.key) }.getOrNull()
            main.post {
                if (seq != loadSeq.get()) return@post // superseded by a newer load
                appliedLoadSeq = seq
                applyLoad(item, detail, startPositionMs, autoplay)
            }
        }
    }

    private fun applyLoad(
        item: MediaItemU,
        detail: uniffi.azurose_bridge.TrackDetailU?,
        startPositionMs: Long,
        autoplay: Boolean,
    ) {
        if (released) return // shutdown raced this load; the player is gone
        currentItemKey = item.key
        currentDetail = detail
        fileLoadedKey = null
        lastPolledPositionMs = -1L
        lastEmittedDurationMs = -1L
        val mediaItem = detail?.toMediaItem() ?: bareMediaItem(item)
        val exo = handle.exo
        // Overrides recorded while enrichment was in flight (seek/pause during load)
        // win over the load's own start/autoplay (review race fix).
        val effectiveStartMs = pendingSeekMs ?: startPositionMs
        val effectiveAutoplay = pendingPausedOverride?.let { !it } ?: autoplay
        pendingSeekMs = null
        pendingPausedOverride = null
        exo.setMediaItem(mediaItem, effectiveStartMs)
        exo.prepare()
        exo.playWhenReady = effectiveAutoplay
        applyReplayGain(item, detail)
        applyVolumeToCurrentPlayer()
    }

    override fun setNext(item: MediaItemU?) {
        // Recorded for the WP6.3 window. WP6.2 plays one item at a time and lets the
        // engine's Ended handling load the successor (a small gap, never a wrong track).
        main.post { pendingNextKey = item?.key }
    }

    override fun isStream(): Boolean = currentIsStream

    override fun setPaused(paused: Boolean) {
        pendingPausedOverride = paused
        main.post { handle.exo.playWhenReady = !paused }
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
                handle.exo.playWhenReady = !handle.exo.playWhenReady
                pendingPausedOverride = !handle.exo.playWhenReady
            }
        }
    }

    override fun seek(positionMs: ULong) {
        val ms = positionMs.toLong().coerceAtLeast(0)
        pendingSeekMs = ms
        main.post { handle.exo.seekTo(ms) }
    }

    override fun stop() {
        // Invalidate any in-flight load enrichment so it cannot resurrect playback
        // after the stop (review race fix).
        loadSeq.incrementAndGet()
        pendingSeekMs = null
        pendingPausedOverride = null
        main.post {
            pendingNextKey = null
            handle.exo.stop()
        }
    }

    override fun setVolume(linear: Double): VolumeApplyU {
        lastEngineVolume = linear.toFloat().coerceIn(0f, 1f)
        if (handle.usbDirect && usbController.hasHardwareVolume()) {
            // EP0 transfers can take ~1 s: never block the coordinator thread on them.
            // While muted the DAC stays at 0; the new level lands on unmute.
            usbIo.submit {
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
            usbIo.submit { usbController.setHardwareVolume(target) }
            return
        }
        main.post { handle.exo.volume = effectiveVolume() }
    }

    override fun setDsp(chain: DspChainU) {
        lastDspChain = chain
        main.post { applyDsp(chain) }
    }

    override fun setPollInterval(intervalMs: ULong) {
        pollIntervalMs = intervalMs.toLong().coerceIn(0, 5_000)
        if (started && pollIntervalMs > 0) {
            main.removeCallbacks(pollRunnable)
            main.post(pollRunnable)
        }
    }

    override fun beginCrossfade(next: MediaItemU, durationMs: ULong): UnitU {
        // Caps report CrossfadeMode.None until WP6.3 wires the engine-driven fade; the
        // engine must not call this. Fail loudly rather than silently gapless-playing.
        throw ForeignCallErrorU.Failed("crossfade unavailable until WP6.3 (next=${next.key})")
    }

    override fun stepCrossfade(baseVol: Double): FadeStepU = FadeStepU.INACTIVE

    override fun completeCrossfade(baseVol: Double, muted: Boolean): CrossfadeSwapU? = null

    override fun cancelCrossfade(restoreVol: Double, muted: Boolean) = Unit

    override fun tick() = Unit

    override fun shutdown() {
        released = true
        loadSeq.incrementAndGet()
        pendingSeekMs = null
        pendingPausedOverride = null
        started = false
        main.removeCallbacks(pollRunnable)
        main.post {
            routeWatcher.stop()
            keepAlive.release()
            usbController.release()
            handle.exo.release()
        }
    }

    override fun supportsVideo(): Boolean = false

    // ----------------------------------------------------------------------------------
    // EngineEventSink (engine -> session player state)
    // ----------------------------------------------------------------------------------

    override fun onSnapshot(snapshot: SnapshotU) {
        cachedSnapshot = snapshot
        main.post { onStateChanged?.invoke() }
    }

    override fun onEngineStopped() {
        cachedSnapshot = null
        main.post { onStateChanged?.invoke() }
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

    override fun onUserSeek() = Unit // position polling reports the new position; WP6.3 crossfade cancel hooks here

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
        return Futures.submit(Callable {
            usbController.setHardwareVolume(target)
            null
        }, usbIo)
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
        applyUsbSettings()
        if (handle.usbDirect) applyDsp(lastDspChain)
    }

    /** Explicit USB permission prompt (custom session command). */
    fun requestUsbPermission() {
        io.submit { usbController.requestPermissionNow() }
    }

    /** The ExoPlayer the session wrapper should expose right now. */
    fun currentPlayer(): Player = handle.exo

    /** The enriched detail of the item last applied by `load` (for playback resumption). */
    fun currentTrackDetail(): uniffi.azurose_bridge.TrackDetailU? = currentDetail

    private fun applyUsbSettings() {
        val s = settings ?: return
        usbController.setWarmupMs(s.androidUsbWarmupMs.toInt())
        usbController.dsdMode = when (s.androidUsbDsdMode) {
            "native" -> dev.okarin.azurose.playback.usb.UsbDsdMode.NATIVE
            "dop" -> dev.okarin.azurose.playback.usb.UsbDsdMode.DOP
            "pcm" -> dev.okarin.azurose.playback.usb.UsbDsdMode.PCM
            else -> dev.okarin.azurose.playback.usb.UsbDsdMode.AUTO
        }
        if (handle.usbDirect) {
            if (s.androidUsbKeepAlive) keepAlive.start() else keepAlive.stop()
        }
    }

    private fun resyncUsbSession() {
        // Opens (or keeps) the DAC session so a later direct select is instant; opening is
        // EP0 work, hence the IO thread. No player swap happens here: the engine's
        // selectOutput drives output changes.
        val s = settings ?: return
        if (!s.androidUsbBitPerfect) return
        runCatching {
            usbController.sync(enabled = true, trackSampleRate = 0, autoRequestPermission = false)
        }
    }

    private fun onUsbDetachedWhileActive() {
        if (!handle.usbDirect) return
        Log.i(TAG, "USB DAC detached while direct; falling back to shared output")
        ensureSharedPlayer()
        emit(
            backendEvent("error") {
                key = currentItemKey
                reason = "USB DAC detached"
                errorKind = "output"
            },
        )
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
            val sink = UsbDirectAudioSink(
                driverProvider = { usbController.activeDriver() },
                sourceBitsProvider = { currentBits },
                powerStateProvider = ::describePowerState,
                dsdRoute = { rate, channels -> usbController.dsdRoute(rate, channels) },
                onStreamConfigured = { spec ->
                    usbController.onStreamConfigured(spec)
                    main.post { onStateChanged?.invoke() }
                },
                onStreamError = { err ->
                    Log.e(TAG, "USB stream error", err)
                    main.post { onUsbStreamError(err) }
                },
            )
            swapHandle(factory.create(handlesAudioFocus = true, usbDirectSink = sink))
            if (settings?.androidUsbKeepAlive == true) keepAlive.start()
        }
        if (!swapped) Log.w(TAG, "USB player swap did not run on the main thread in time")
    }

    private fun ensureSharedPlayer() {
        if (!handle.usbDirect) return
        val swapped = onMainSync {
            swapHandle(factory.create(handlesAudioFocus = true))
            keepAlive.stop()
        }
        if (!swapped) Log.w(TAG, "shared player swap did not run on the main thread in time")
    }

    private fun onUsbStreamError(err: Throwable) {
        if (!handle.usbDirect) return // a released player's sink failing late: not ours anymore
        Log.e(TAG, "USB direct sink failed; falling back to shared output", err)
        ensureSharedPlayer()
        emit(
            backendEvent("error") {
                key = currentItemKey
                reason = err.message ?: "USB stream error"
                errorKind = "output"
            },
        )
    }

    /** Swaps the live handle, carrying the current item/position/play state across. */
    private fun swapHandle(newHandle: PlayerHandle) {
        val old = handle
        val item = old.exo.currentMediaItem
        val position = old.exo.currentPosition
        val wasPlaying = old.exo.playWhenReady
        handle = newHandle
        newHandle.exo.addListener(playerListener)
        old.exo.removeListener(playerListener)
        if (item != null) {
            newHandle.exo.setMediaItem(item, position.coerceAtLeast(0))
            newHandle.exo.prepare()
        }
        newHandle.exo.playWhenReady = wasPlaying
        onPlayerSwapped?.invoke(newHandle.exo)
        old.exo.release()
        lastDspChain?.let { applyDsp(it) }
        applyReplayGainForCurrent()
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
        val peq = chain?.peq
        handle.parametricEq.setConfig(
            PeqConfig(
                enabled = peq != null,
                effectivePreampDb = peq?.preampDb ?: 0.0,
                bands = peq?.bands ?: emptyList(),
            ),
        )
        // ReplayGain mode takes effect per-track in applyReplayGain; mode "no" beyond that
        // is handled there via currentGainDb == null.
    }

    /** Recomputes the per-track gain from the last DSP chain + current item tags (main). */
    private fun applyReplayGain(item: MediaItemU, detail: uniffi.azurose_bridge.TrackDetailU?) {
        val mode = lastDspChain?.replayGainMode ?: "no"
        val gainDb = when (mode) {
            "track" -> item.gain?.trackGainDb ?: detail?.replayGainTrackDb
            "album" -> item.gain?.albumGainDb ?: detail?.replayGainAlbumDb
            else -> null
        }
        currentGainDb = gainDb
        applyReplayGainForCurrent()
    }

    private fun applyReplayGainForCurrent() {
        // Legacy split (see ReplayGainAudioProcessor): boosts go through the processor,
        // attenuation through player volume at the track boundary.
        val db = currentGainDb ?: 0.0
        handle.replayGain.gain = if (db > 0) Math.pow(10.0, db / 20.0).toFloat() else 1f
        if (!handle.usbDirect) applyVolumeToCurrentPlayer()
    }

    private fun effectiveVolume(): Float =
        scaledVolume(lastEngineVolume, currentGainDb, isMuted)

    private fun applyVolumeToCurrentPlayer() {
        // ExoPlayer volume must be set on its application thread; callers include engine
        // threads (setVolume), so always hop. The assignment is idempotent.
        main.post {
            if (handle.usbDirect) return@post // bit-perfect path: the sink never scales samples
            handle.exo.volume = effectiveVolume()
        }
    }

    private fun bareMediaItem(item: MediaItemU): Media3MediaItem {
        val uri = when (val source = item.source) {
            is MediaSourceU.LocalFile -> Uri.fromFile(File(source.path))
            is MediaSourceU.Stream -> Uri.parse(source.url)
            is MediaSourceU.StreamWithVideo -> Uri.parse(source.audioUrl)
            is MediaSourceU.Uri -> Uri.parse(source.uri)
        }
        return Media3MediaItem.Builder().setMediaId(item.key).setUri(uri).build()
    }

    private fun currentOutputStatus(): OutputStatusU {
        val direct = handle.usbDirect
        return OutputStatusU(
            directActive = direct,
            bitPerfectKind = if (direct) BitPerfectKindU.DIRECT else BitPerfectKindU.UNKNOWN,
            bitPerfectText = if (direct) "USB DAC (direct)" else "",
            volumeHint = if (direct) {
                if (usbController.hasHardwareVolume()) "Hardware volume on the DAC" else "Samples stay at 100%"
            } else {
                ""
            },
            mixerControl = null,
            bridgeNodeId = null,
            input = null,
            output = null,
        )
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

        private fun nextRepeat(current: String): String = when (current) {
            "off" -> "all"
            "all" -> "one"
            else -> "off"
        }
    }
}
