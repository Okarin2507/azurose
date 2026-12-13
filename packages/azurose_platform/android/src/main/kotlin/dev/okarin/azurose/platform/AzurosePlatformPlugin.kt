package dev.okarin.azurose.platform

import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.core.content.ContextCompat
import dev.okarin.azurose.playback.AzuroseMediaService
import dev.okarin.azurose.playback.AzuroseMobileBackend
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.MethodChannel.MethodCallHandler
import io.flutter.plugin.common.MethodChannel.Result
import io.flutter.plugin.common.StandardMethodCodec
import java.util.concurrent.Executors
import uniffi.azurose_bridge.engineInit
import uniffi.azurose_bridge.engineInstanceId
import uniffi.azurose_bridge.engineIsRunning
import uniffi.azurose_bridge.engineRegisterBackend

/**
 * Flutter plugin entry point (WP6.2). Registration order is the whole ballgame for the
 * one-engine rule (D-12):
 *
 * 1. The Flutter engine attaches this plugin **before** Dart code runs, so registering
 *    the singleton [AzuroseMobileBackend] here guarantees Dart's first frb `init` adopts
 *    the Media3 backend instead of building a silent one.
 * 2. With no UI at all, `AzuroseMediaService` calls the uniffi `engine_init` itself with
 *    the same singleton — same Rust engine, whichever path ran first.
 *
 * The method channel is intentionally tiny (see `lib/azurose_platform.dart` in Dart):
 * `ensureEngine` makes sure both the service and the Rust engine are up, then Dart inits
 * the bridge against the already-running engine. `engineInit` builds the Rust runtime, so
 * it runs on [io], never on the main thread where the channel handler is invoked; the
 * `Result` is completed back on the main handler (review finding).
 */
class AzurosePlatformPlugin : FlutterPlugin {
    private var channel: MethodChannel? = null
    private lateinit var backend: AzuroseMobileBackend
    private val main = Handler(Looper.getMainLooper())
    private val io = Executors.newSingleThreadExecutor { r ->
        Thread(r, "azurose-plugin-io").apply { isDaemon = true }
    }

    override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        val context = binding.applicationContext
        backend = AzuroseMobileBackend.getOrCreate(context)
        val registered = engineRegisterBackend(backend)
        Log.i(
            TAG,
            "mobile backend registered=$registered running=${engineIsRunning()} id=${engineInstanceId()}",
        )
        channel = MethodChannel(
            binding.binaryMessenger,
            CHANNEL,
            StandardMethodCodec.INSTANCE,
        ).apply { setMethodCallHandler(Handler(context)) }
    }

    override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        channel?.setMethodCallHandler(null)
        channel = null
        io.shutdown()
    }

    private inner class Handler(private val context: Context) : MethodCallHandler {
        override fun onMethodCall(call: MethodCall, result: Result) {
            when (call.method) {
                "ensureEngine" -> ensureEngine(result)
                "engineInstanceId" -> result.success(engineInstanceId().toLong())
                else -> result.notImplemented()
            }
        }

        private fun ensureEngine(result: Result) {
            // A live session must exist independent of the Activity: start the service
            // (its onCreate inits the engine with this same backend singleton). Starting
            // the service itself is a cheap binder call and stays on the caller thread.
            startService()
            if (engineIsRunning()) {
                result.success(true)
                return
            }
            // engineInit constructs the Rust runtime + coordinator: off the main thread,
            // completing the channel Result back on main (review finding).
            io.submit {
                try {
                    val info = engineInit(context.filesDir.absolutePath, backend)
                    Log.i(TAG, "ensureEngine init: ${info.appDir} backend=${info.backend} reused=${info.reused}")
                    main.post { result.success(true) }
                } catch (e: Exception) {
                    Log.e(TAG, "ensureEngine engineInit failed", e)
                    main.post { result.success(false) }
                }
            }
        }

        private fun startService() {
            runCatching {
                ContextCompat.startForegroundService(
                    context,
                    Intent(context, AzuroseMediaService::class.java),
                )
            }.onFailure { Log.w(TAG, "startForegroundService failed: ${it.message}") }
        }
    }

    private companion object {
        const val TAG = "AzurosePlatformPlugin"
        const val CHANNEL = "dev.okarin.azurose/platform"
    }
}
