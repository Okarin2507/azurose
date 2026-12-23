package dev.okarin.azurose.playback

import androidx.media3.common.DeviceInfo
import androidx.media3.common.ForwardingSimpleBasePlayer
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlin.math.roundToInt
import uniffi.azurose_bridge.SnapshotU
import uniffi.azurose_bridge.UsbHardwareVolumeDto

/**
 * The hooks [AzurosePlayer] needs from its owner (WP6.2: the mobile backend, replacing the
 * legacy `PlaybackCoordinator` + `PlaybackHub` pair).
 *
 * Everything here is an execution seam, not policy: transport verbs go straight to the Rust
 * engine (uniffi `engineSend`), the reported shuffle/repeat/skip state comes from the latest
 * engine snapshot the backend cached, and USB hardware volume comes from the DAC controller.
 * Queue/window/crossfade decisions stay in the engine (WP6.3).
 */
interface AzurosePlayerHooks {
    /** Invoked (main thread) whenever the reported state may have changed. */
    var onStateChanged: (() -> Unit)?

    /** The latest engine snapshot, or null before the first one arrives. */
    fun snapshot(): SnapshotU?

    /** The USB DAC hardware volume, while a direct session owns a DAC with one. */
    fun usbVolume(): UsbHardwareVolumeDto?

    fun skipNext()
    fun skipPrevious()
    fun stepPrevious()
    fun resumeEngine()
    fun onUserSeek()
    fun setRepeat(mode: Int)
    fun setShuffle(enabled: Boolean)
    fun setUsbHardwareVolume(normalized: Float): ListenableFuture<*>
    fun stepUsbHardwareVolume(delta: Float): ListenableFuture<*>
}

/**
 * The player the media session exposes to the lockscreen, notification, Bluetooth and
 * Android Auto.
 *
 * It forwards everything to ExoPlayer except what depends on the Rust queue: skip, shuffle
 * and repeat are routed to the engine through [hooks], and the reported shuffle/repeat state
 * and available skip commands come from the engine snapshot (ExoPlayer only knows its own
 * small timeline). A backend player swap (shared <-> USB-direct output) keeps talking to
 * this wrapper via `setPlayer` (legacy `ForwardingSimpleBasePlayer` behaviour, kept).
 *
 * When Direct USB owns a DAC with UAC hardware volume control, this player exposes
 * [DeviceInfo.PLAYBACK_TYPE_REMOTE] so Android's system volume HUD and physical volume keys
 * (foreground, background, lockscreen and screen-off) adjust the DAC's hardware Feature
 * Unit directly without altering PCM bits.
 */
@UnstableApi
class AzurosePlayer(
    exo: Player,
    private val hooks: AzurosePlayerHooks,
) : ForwardingSimpleBasePlayer(exo) {

    private var preMuteNormalized: Float = 0.5f

    init {
        hooks.onStateChanged = { invalidateState() }
    }

    /** Points the session wrapper at a swapped-in player (shared <-> USB-direct output). */
    fun swapPlayer(player: Player) {
        setPlayer(player)
    }

    override fun getState(): State {
        val base = super.getState()
        val s = hooks.snapshot()
        val usbVol = hooks.usbVolume()

        val commandsBuilder = base.availableCommands.buildUpon()
        if (s != null) {
            commandsBuilder
                .add(Player.COMMAND_SET_SHUFFLE_MODE)
                .add(Player.COMMAND_SET_REPEAT_MODE)
                .addIf(Player.COMMAND_SEEK_TO_NEXT, s.canNext)
                .addIf(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM, s.canNext)
                .removeIf(Player.COMMAND_SEEK_TO_NEXT, !s.canNext)
                .removeIf(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM, !s.canNext)
                // Always allow Previous (matches legacy AzurosePlayer): past 3 s it restarts the track.
                .add(Player.COMMAND_SEEK_TO_PREVIOUS)
                .addIf(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM, s.canPrevious)
                .removeIf(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM, !s.canPrevious)
        }
        if (usbVol != null) {
            commandsBuilder
                .add(Player.COMMAND_GET_DEVICE_VOLUME)
                .add(Player.COMMAND_SET_DEVICE_VOLUME_WITH_FLAGS)
                .add(Player.COMMAND_ADJUST_DEVICE_VOLUME_WITH_FLAGS)
        }

        val builder = base.buildUpon().setAvailableCommands(commandsBuilder.build())
        if (s != null) {
            builder
                .setShuffleModeEnabled(s.shuffle)
                .setRepeatMode(
                    when (s.repeatMode) {
                        "all" -> Player.REPEAT_MODE_ALL
                        "one" -> Player.REPEAT_MODE_ONE
                        else -> Player.REPEAT_MODE_OFF
                    },
                )
        }
        if (usbVol != null) {
            val step = (usbVol.normalized * USB_VOLUME_STEPS).roundToInt().coerceIn(0, USB_VOLUME_STEPS)
            builder
                .setDeviceInfo(REMOTE_USB_DEVICE_INFO)
                .setDeviceVolume(step)
                .setIsDeviceMuted(step == 0)
        }
        return builder.build()
    }

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
        // Hardware/Bluetooth Play while the engine restored a paused session that has not
        // yet been loaded into ExoPlayer: ask the engine to start it rather than flipping
        // playWhenReady on an empty timeline.
        if (shouldResumeEngineOnPlay(playWhenReady, player.mediaItemCount, hooks.snapshot())) {
            hooks.resumeEngine()
            return Futures.immediateVoidFuture()
        }
        return super.handleSetPlayWhenReady(playWhenReady)
    }

    override fun handleSetDeviceVolume(deviceVolume: Int, flags: Int): ListenableFuture<*> {
        if (hooks.usbVolume() != null) {
            val norm = (deviceVolume.toFloat() / USB_VOLUME_STEPS).coerceIn(0f, 1f)
            if (norm > 0.01f) preMuteNormalized = norm
            return hooks.setUsbHardwareVolume(norm)
        }
        return super.handleSetDeviceVolume(deviceVolume, flags)
    }

    override fun handleIncreaseDeviceVolume(flags: Int): ListenableFuture<*> {
        if (hooks.usbVolume() != null) {
            return hooks.stepUsbHardwareVolume(1f / USB_VOLUME_STEPS)
        }
        return super.handleIncreaseDeviceVolume(flags)
    }

    override fun handleDecreaseDeviceVolume(flags: Int): ListenableFuture<*> {
        if (hooks.usbVolume() != null) {
            return hooks.stepUsbHardwareVolume(-1f / USB_VOLUME_STEPS)
        }
        return super.handleDecreaseDeviceVolume(flags)
    }

    override fun handleSetDeviceMuted(muted: Boolean, flags: Int): ListenableFuture<*> {
        val cur = hooks.usbVolume()
        if (cur != null) {
            if (muted && cur.normalized > 0.01f) preMuteNormalized = cur.normalized
            return hooks.setUsbHardwareVolume(if (muted) 0f else preMuteNormalized.coerceIn(0.05f, 1f))
        }
        return super.handleSetDeviceMuted(muted, flags)
    }

    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int): ListenableFuture<*> {
        val current = player.currentMediaItemIndex
        when (seekCommand) {
            // "Next" always moves on in the engine's queue, even when the timeline's next
            // item is the current one (repeat one, or a one-item window).
            Player.COMMAND_SEEK_TO_NEXT,
            Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> hooks.skipNext()
            // "Previous" follows the engine queue too (it cannot be derived from the window
            // index: with repeat one the target index equals the current one). The engine's
            // Previous implements the past-3s-restart rule, so both verbs converge there;
            // stepPrevious is kept distinct for the WP6.3 window work.
            Player.COMMAND_SEEK_TO_PREVIOUS -> hooks.skipPrevious()
            Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> hooks.stepPrevious()
            Player.COMMAND_SEEK_TO_MEDIA_ITEM -> when {
                mediaItemIndex > current -> hooks.skipNext()
                mediaItemIndex < current -> hooks.stepPrevious()
                else -> {
                    hooks.onUserSeek()
                    return super.handleSeek(mediaItemIndex, positionMs, seekCommand)
                }
            }
            else -> {
                hooks.onUserSeek()
                return super.handleSeek(mediaItemIndex, positionMs, seekCommand)
            }
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleSetRepeatMode(repeatMode: Int): ListenableFuture<*> {
        hooks.setRepeat(repeatMode)
        return Futures.immediateVoidFuture()
    }

    override fun handleSetShuffleModeEnabled(shuffleModeEnabled: Boolean): ListenableFuture<*> {
        hooks.setShuffle(shuffleModeEnabled)
        return Futures.immediateVoidFuture()
    }

    internal companion object {
        const val USB_VOLUME_STEPS = 32
        val REMOTE_USB_DEVICE_INFO: DeviceInfo = DeviceInfo.Builder(DeviceInfo.PLAYBACK_TYPE_REMOTE)
            .setMinVolume(0)
            .setMaxVolume(USB_VOLUME_STEPS)
            .build()

        internal fun shouldResumeEngineOnPlay(
            playWhenReady: Boolean,
            mediaItemCount: Int,
            snapshot: SnapshotU?,
        ): Boolean = playWhenReady &&
            mediaItemCount == 0 &&
            snapshot != null &&
            !snapshot.currentKey.isNullOrEmpty() &&
            !snapshot.playing
    }
}
