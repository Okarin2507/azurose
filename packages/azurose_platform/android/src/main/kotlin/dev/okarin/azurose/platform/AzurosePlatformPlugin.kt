package dev.okarin.azurose.platform

import android.content.Context
import android.content.Intent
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
 * the bridge against the already-running engine.
 */
class AzurosePlatformPlugin : FlutterPlugin {
    private var channel: MethodChannel? = null
    private lateinit var backend: AzuroseMobileBackend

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
    }

    private inner class Handler(private val context: Context) : MethodCallHandler {
        override fun onMethodCall(call: MethodCall, result: Result) {
            when (call.method) {
                "ensureEngine" -> result.success(ensureEngine())
                "engineInstanceId" -> result.success(engineInstanceId().toLong())
                else -> result.notImplemented()
            }
        }

        private fun ensureEngine(): Boolean {
            // A live session must exist independent of the Activity: start the service
            // (its onCreate inits the engine with this same backend singleton).
            runCatching {
                ContextCompat.startForegroundService(
                    context,
                    Intent(context, AzuroseMediaService::class.java),
                )
            }.onFailure { Log.w(TAG, "startForegroundService failed: ${it.message}") }
            if (engineIsRunning()) return true
            return try {
                val info = engineInit(context.filesDir.absolutePath, backend)
                Log.i(TAG, "ensureEngine init: ${info.appDir} backend=${info.backend} reused=${info.reused}")
                true
            } catch (e: Exception) {
                Log.e(TAG, "ensureEngine engineInit failed", e)
                false
            }
        }
    }

    private companion object {
        const val TAG = "AzurosePlatformPlugin"
        const val CHANNEL = "dev.okarin.azurose/platform"
    }
}
