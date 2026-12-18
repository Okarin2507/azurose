package dev.okarin.azurose.playback

import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.StandardMethodCodec
import io.flutter.view.TextureRegistry
import kotlin.math.roundToInt

/**
 * WP10.4: feeds ExoPlayer's decoded video into Flutter's `Texture` widget through a
 * [TextureRegistry.SurfaceProducer]. One producer exists only between Dart's `attach` and
 * `detach` calls (while a music video is shown); nothing is allocated or registered otherwise.
 *
 * The [TextureRegistry.SurfaceProducer.Callback] re-attaches the current surface after the app
 * returns from background (`onSurfaceAvailable`) and detaches on `onSurfaceCleanup`, so
 * ExoPlayer never renders to a destroyed surface.
 */
class AndroidVideoTextureChannel(
    private val messenger: BinaryMessenger,
    private val textureRegistry: TextureRegistry,
    private val backend: AzuroseMobileBackend,
) {
    private var channel: MethodChannel? = null
    private var producer: TextureRegistry.SurfaceProducer? = null
    private var lastWidth = 0
    private var lastHeight = 0

    private val surfaceCallback = object : TextureRegistry.SurfaceProducer.Callback {
        override fun onSurfaceAvailable() {
            producer?.let { backend.setVideoSurface(it.surface) }
        }

        override fun onSurfaceCleanup() {
            backend.setVideoSurface(null)
        }
    }

    fun attach() {
        channel = MethodChannel(
            messenger,
            CHANNEL,
            StandardMethodCodec.INSTANCE,
        ).apply { setMethodCallHandler(::onMethodCall) }
    }

    fun dispose() {
        detachProducer()
        channel?.setMethodCallHandler(null)
        channel = null
    }

    private fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "attach" -> attachProducer(result)
            "setSize" -> setSize(call, result)
            "detach" -> {
                detachProducer()
                result.success(null)
            }
            else -> result.notImplemented()
        }
    }

    private fun attachProducer(result: MethodChannel.Result) {
        producer?.let {
            result.success(it.id())
            return
        }
        try {
            val created = textureRegistry.createSurfaceProducer()
            created.setCallback(surfaceCallback)
            producer = created
            lastWidth = 0
            lastHeight = 0
            backend.setVideoSurface(created.surface)
            result.success(created.id())
        } catch (e: Exception) {
            producer = null
            result.error("attach_failed", e.message ?: "could not create surface producer", null)
        }
    }

    private fun setSize(call: MethodCall, result: MethodChannel.Result) {
        val widthValue = (call.argument<Any>("width") as? Number)?.toDouble()
        val heightValue = (call.argument<Any>("height") as? Number)?.toDouble()
        val current = producer
        if (current != null && widthValue != null && heightValue != null &&
            widthValue.isFinite() && heightValue.isFinite() &&
            widthValue > 0.0 && heightValue > 0.0
        ) {
            val width = widthValue.coerceIn(1.0, MAX_TEXTURE_SIDE.toDouble()).roundToInt()
            val height = heightValue.coerceIn(1.0, MAX_TEXTURE_SIDE.toDouble()).roundToInt()
            if (width != lastWidth || height != lastHeight) {
                lastWidth = width
                lastHeight = height
                runCatching { current.setSize(width, height) }
            }
        }
        result.success(null)
    }

    private fun detachProducer() {
        backend.setVideoSurface(null)
        lastWidth = 0
        lastHeight = 0
        val current = producer ?: return
        producer = null
        runCatching { current.setCallback(null) }
        runCatching { current.release() }
    }

    companion object {
        const val CHANNEL = "dev.okarin.azurose/video"
        private const val MAX_TEXTURE_SIDE = 16384
    }
}
