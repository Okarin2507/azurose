package dev.okarin.azurose

import dev.okarin.azurose.playback.AndroidVideoTextureChannel
import dev.okarin.azurose.playback.AzuroseMobileBackend
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    private var videoTextureChannel: AndroidVideoTextureChannel? = null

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
}
