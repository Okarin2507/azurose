package dev.okarin.azurose.playback

import android.content.Context
import android.os.Handler
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem as Media3MediaItem
import androidx.media3.common.util.UnstableApi
import android.net.Uri
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.audio.AudioRendererEventListener
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.video.MediaCodecVideoRenderer
import androidx.media3.exoplayer.video.VideoRendererEventListener
import dev.okarin.azurose.playback.dsd.DsdExtractorsFactory
import dev.okarin.azurose.playback.dsd.DsdPcmAudioRenderer
import dev.okarin.azurose.playback.dsp.ParametricEqAudioProcessor
import dev.okarin.azurose.playback.dsp.ReplayGainAudioProcessor
import uniffi.azurose_bridge.dsdPcmRate as rustDsdPcmRate

/**
 * An ExoPlayer with its own PEQ and ReplayGain processors (processors cannot be shared between sinks).
 * [usbDirect]: true when backed by [UsbDirectAudioSink] (userspace UAC1/UAC2 bit-perfect driver,
 * bypassing Android's AudioFlinger, mixer, PEQ and ReplayGain completely).
 */
class PlayerHandle(
    val exo: ExoPlayer,
    val parametricEq: ParametricEqAudioProcessor,
    val replayGain: ReplayGainAudioProcessor,
    val usbDirect: Boolean,
)

/**
 * WP10.4: builds Media3 sources for the playback window. A `StreamWithVideo` item carries a
 * [VideoStreamTag] with two adaptive URLs; those are wrapped in a [MergingMediaSource] so the
 * video and audio tracks are played together. A muxed/identical URL stays a single source.
 */
@UnstableApi
class PlaybackMediaSources internal constructor(
    context: Context,
    preloadCoordinator: GooglevideoPreloadCoordinator?,
) {
    constructor(context: Context) : this(context, null)

    private val factory = DefaultMediaSourceFactory(
        DefaultDataSource.Factory(context, GooglevideoDataSource.Factory(preloadCoordinator)),
        DsdExtractorsFactory(),
    )

    fun sourcesFor(items: List<Media3MediaItem>): List<MediaSource> = items.map(::sourceFor)

    fun sourceFor(mediaItem: Media3MediaItem): MediaSource {
        val tag = mediaItem.localConfiguration?.tag as? VideoStreamTag
        val parts = tag?.parts.orEmpty()
        if (parts.size > 1) {
            val children = parts.map { url ->
                factory.createMediaSource(
                    mediaItem.buildUpon().setUri(Uri.parse(url)).build(),
                )
            }
            return MergingMediaSource(*children.toTypedArray())
        }
        val url = parts.firstOrNull()
        val item = if (url != null) {
            mediaItem.buildUpon().setUri(Uri.parse(url)).build()
        } else {
            mediaItem
        }
        return factory.createMediaSource(item)
    }
}

/**
 * Builds the music players. A Direct USB player swaps the sink for [UsbDirectAudioSink] so
 * bit-perfect PCM goes straight to our Rust USBFS driver.
 */
@UnstableApi
class PlayerFactory internal constructor(
    private val context: Context,
    private val preloadCoordinator: GooglevideoPreloadCoordinator?,
) {
    constructor(context: Context) : this(context, null)

    fun create(
        handlesAudioFocus: Boolean,
        usbDirectSink: AudioSink? = null,
        dsdPcmRate: (dsdRate: Int, channels: Int) -> Int = ::defaultDsdPcmRate,
    ): PlayerHandle {
        val parametricEq = ParametricEqAudioProcessor()
        val replayGain = ReplayGainAudioProcessor()
        val isUsbDirect = usbDirectSink != null
        val renderers = object : DefaultRenderersFactory(context) {
            override fun buildAudioSink(
                context: Context,
                enableFloatOutput: Boolean,
                enableAudioTrackPlaybackParams: Boolean,
            ): AudioSink = usbDirectSink ?: DefaultAudioSink.Builder(context)
                .setEnableFloatOutput(enableFloatOutput)
                .setEnableAudioOutputPlaybackParameters(enableAudioTrackPlaybackParams)
                .setAudioProcessors(arrayOf(parametricEq, replayGain))
                .build()

            // MediaCodecAudioRenderer (from super) takes DSD first when the sink accepts it directly
            // (codec bypass); otherwise the DSD -> PCM renderer, bound to the same sink, decodes it.
            override fun buildAudioRenderers(
                context: Context,
                extensionRendererMode: Int,
                mediaCodecSelector: MediaCodecSelector,
                enableDecoderFallback: Boolean,
                audioSink: AudioSink,
                eventHandler: Handler,
                eventListener: AudioRendererEventListener,
                out: ArrayList<Renderer>,
            ) {
                super.buildAudioRenderers(
                    context, extensionRendererMode, mediaCodecSelector, enableDecoderFallback,
                    audioSink, eventHandler, eventListener, out,
                )
                out.add(DsdPcmAudioRenderer(eventHandler, eventListener, audioSink, dsdPcmRate))
            }

            // Re-init hardware video codecs instead of calling dynamic `MediaCodec.setOutputSurface()`
            // when swapping surfaces (e.g. ExoPlayer's 5-buffer PlaceholderSurface -> Flutter's
            // 8-buffer ImageReaderSurfaceProducer on MV autoplay or background/foreground resume).
            // Qualcomm OMX (`OMX.qcom.video.decoder.*`) rejects dynamic swaps to surfaces requiring
            // more undequeued buffers with `IllegalArgumentException`, aborting MV playback.
            override fun buildVideoRenderers(
                context: Context,
                extensionRendererMode: Int,
                mediaCodecSelector: MediaCodecSelector,
                enableDecoderFallback: Boolean,
                eventHandler: Handler,
                eventListener: VideoRendererEventListener,
                allowedVideoJoiningTimeMs: Long,
                out: ArrayList<Renderer>,
            ) {
                val builder = MediaCodecVideoRenderer.Builder(context)
                    .setCodecAdapterFactory(getCodecAdapterFactory())
                    .setMediaCodecSelector(mediaCodecSelector)
                    .setAllowedJoiningTimeMs(allowedVideoJoiningTimeMs)
                    .setEnableDecoderFallback(enableDecoderFallback)
                    .setEventHandler(eventHandler)
                    .setEventListener(eventListener)
                    .setMaxDroppedFramesToNotify(MAX_DROPPED_VIDEO_FRAME_COUNT_TO_NOTIFY)
                out.add(
                    object : MediaCodecVideoRenderer(builder) {
                        override fun codecNeedsSetOutputSurfaceWorkaround(name: String): Boolean =
                            name.startsWith("OMX.qcom.", ignoreCase = true) ||
                                super.codecNeedsSetOutputSurfaceWorkaround(name)
                    },
                )
            }
        }
        val player = ExoPlayer.Builder(context, renderers)
            // Handles local files, content://, and chunked HTTPS googlevideo.com YTM streams
            // with client-matching browser headers.
            .setMediaSourceFactory(
                DefaultMediaSourceFactory(
                    DefaultDataSource.Factory(context, GooglevideoDataSource.Factory(preloadCoordinator)),
                    DsdExtractorsFactory(),
                ),
            )
            .setLoadControl(buildLoadControl(isUsbDirect))
            .setAudioAttributes(MUSIC, handlesAudioFocus)
            // When our USB driver claims the DAC, Linux detaches snd-usb-audio which makes Android
            // broadcast AUDIO_BECOMING_NOISY; Direct USB handles physical unplug via UsbManager
            // ACTION_USB_DEVICE_DETACHED instead. Every other connect/disconnect pause (both modes)
            // comes from AudioRouteWatcher in the mobile backend.
            .setHandleAudioBecomingNoisy(!isUsbDirect)
            .setWakeMode(C.WAKE_MODE_LOCAL) // keep the CPU awake with the screen off
            .build()
        return PlayerHandle(player, parametricEq, replayGain, isUsbDirect)
    }

    companion object {
        internal const val SHARED_STREAM_MIN_BUFFER_MS = 15_000
        internal const val SHARED_STREAM_MAX_BUFFER_MS = 50_000
        internal const val SHARED_STREAM_TARGET_BUFFER_BYTES = 24 * 1024 * 1024
        internal const val SHARED_STREAM_BUFFER_FOR_PLAYBACK_MS = 400
        internal const val SHARED_STREAM_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS = 1_200

        /**
         * Shared output trims ExoPlayer's streaming playback buffer to 400 ms / 1.2 s rebuffer
         * (with a 15–50 s steady-state streaming window capped at 24 MiB so HD video cannot
         * grow unbounded, backed by background disk head-prefill over pooled HTTP/2) while
         * preserving Media3's local-playback defaults untouched. Direct USB keeps Media3's
         * conservative defaults to protect external DAC clocks from underruns.
         */
        internal fun buildLoadControl(isUsbDirect: Boolean): LoadControl =
            if (isUsbDirect) {
                DefaultLoadControl()
            } else {
                DefaultLoadControl.Builder()
                    .setTargetBufferBytes(SHARED_STREAM_TARGET_BUFFER_BYTES)
                    .setBufferDurationsMsForStreaming(
                        SHARED_STREAM_MIN_BUFFER_MS,
                        SHARED_STREAM_MAX_BUFFER_MS,
                        SHARED_STREAM_BUFFER_FOR_PLAYBACK_MS,
                        SHARED_STREAM_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS,
                    )
                    .build()
            }

        val MUSIC: AudioAttributes = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()
    }
}

/** Cap for DSD -> PCM decoding: keeps DSD's ultrasonic noise out of the output (DSD64 -> 176.4 kHz). */
private const val DSD_PCM_MAX_RATE = 176_400u

/** The PCM rate DSD is decoded to for AudioFlinger outputs; 0 when the DSD rate is unsupported. */
@Suppress("UNUSED_PARAMETER")
fun defaultDsdPcmRate(dsdRate: Int, channels: Int): Int =
    if (dsdRate <= 0) 0 else rustDsdPcmRate(dsdRate.toUInt(), DSD_PCM_MAX_RATE, emptyList()).toInt()
