package dev.okarin.azurose

import android.content.Context
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.view.Display
import dev.okarin.azurose.playback.AndroidVideoTextureChannel
import dev.okarin.azurose.playback.AzuroseMobileBackend
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    private var videoTextureChannel: AndroidVideoTextureChannel? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestPreferredDisplayMode()
    }

    override fun onResume() {
        super.onResume()
        requestPreferredDisplayMode()
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // WP10.4: the music-video SurfaceProducer channel. It has no conflict with
        // AzurosePlatformPlugin (which owns the platform/backend channels): this one only
        // bridges Flutter's TextureRegistry to the existing AzuroseMobileBackend singleton.
        val backend = AzuroseMobileBackend.getOrCreate(applicationContext)
        videoTextureChannel = AndroidVideoTextureChannel(
            flutterEngine.dartExecutor.binaryMessenger,
            flutterEngine.renderer,
            backend,
        ).also { it.attach() }
    }

    override fun cleanUpFlutterEngine(flutterEngine: FlutterEngine) {
        videoTextureChannel?.dispose()
        videoTextureChannel = null
        super.cleanUpFlutterEngine(flutterEngine)
    }

    /**
     * Request the highest refresh-rate display mode matching the current physical resolution
     * (unless system Battery Saver is active), so OEM policies that cap SurfaceView apps at
     * 60 Hz unlock native 90/120/144 Hz scrolling and animations.
     */
    private fun requestPreferredDisplayMode() {
        val powerManager = getSystemService(Context.POWER_SERVICE) as? PowerManager
        if (powerManager?.isPowerSaveMode == true) {
            val attrs = window.attributes
            if (attrs.preferredDisplayModeId != 0) {
                attrs.preferredDisplayModeId = 0
                window.attributes = attrs
            }
            return
        }
        val activeDisplay: Display = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            display ?: return
        } else {
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay ?: return
        }
        val current = activeDisplay.mode
        val best = activeDisplay.supportedModes
            .filter {
                it.physicalWidth == current.physicalWidth &&
                    it.physicalHeight == current.physicalHeight
            }
            .maxByOrNull { it.refreshRate }
            ?: return
        val attrs = window.attributes
        if (attrs.preferredDisplayModeId != best.modeId) {
            attrs.preferredDisplayModeId = best.modeId
            window.attributes = attrs
        }
    }
}
