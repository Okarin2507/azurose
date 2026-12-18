package dev.okarin.azurose.platform

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import dev.okarin.azurose.data.library.AppPermissions
import dev.okarin.azurose.data.library.ContentResolverOpener
import dev.okarin.azurose.data.library.LibraryFeedRefresher
import dev.okarin.azurose.playback.AzuroseMediaService
import dev.okarin.azurose.playback.AzuroseMobileBackend
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.MethodChannel.MethodCallHandler
import io.flutter.plugin.common.MethodChannel.Result
import io.flutter.plugin.common.PluginRegistry
import io.flutter.plugin.common.StandardMethodCodec
import java.util.concurrent.Executors
import uniffi.azurose_bridge.EngineCommandU
import uniffi.azurose_bridge.engineInit
import uniffi.azurose_bridge.engineInstanceId
import uniffi.azurose_bridge.engineIsRunning
import uniffi.azurose_bridge.engineRegisterBackend
import uniffi.azurose_bridge.engineRegisterUriOpener
import uniffi.azurose_bridge.engineSend

/**
 * Flutter plugin entry point (WP6.2, WP6.4, WP6.5). Registration order is the whole ballgame
 * for the one-engine rule (D-12):
 *
 * 1. The Flutter engine attaches this plugin **before** Dart code runs, so registering the
 *    singleton [AzuroseMobileBackend] here guarantees Dart's first frb `init` adopts the
 *    Media3 backend instead of building a silent one.
 * 2. With no UI at all, `AzuroseMediaService` calls the uniffi `engine_init` itself with the
 *    same singleton — same Rust engine, whichever path ran first.
 *
 * WP6.5 adds Android 13+ runtime permissions through [ActivityAware]: `checkPermissions` and
 * `requestPermissions` return `{audio, notifications}`. The Activity is held only while
 * attached (never across configuration changes or leaks); permission checks run off the main
 * thread, while launching the system prompt and completing its result happen on the main
 * handler. `refreshLibraryFeed` re-gathers the MediaStore/SAF feed and rescans through it.
 */
class AzurosePlatformPlugin :
    FlutterPlugin,
    ActivityAware,
    PluginRegistry.RequestPermissionsResultListener {
    private var channel: MethodChannel? = null
    private lateinit var backend: AzuroseMobileBackend
    // Kept alive for the process: the Rust side holds the foreign callback (WP6.4).
    private lateinit var uriOpener: ContentResolverOpener
    private lateinit var appContext: Context
    private val main = Handler(Looper.getMainLooper())
    private val io = Executors.newSingleThreadExecutor { r ->
        Thread(r, "azurose-plugin-io").apply { isDaemon = true }
    }

    // ActivityAware: only a live reference while attached; removed on detach/config changes.
    private var activityBinding: ActivityPluginBinding? = null
    private var activity: Activity? = null
    private var nextRequestCode = REQUEST_BASE
    private var pendingCode = -1
    private var pendingResult: Result? = null

    override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        appContext = binding.applicationContext
        backend = AzuroseMobileBackend.getOrCreate(appContext)
        val registered = engineRegisterBackend(backend)
        uriOpener = ContentResolverOpener(appContext.contentResolver)
        val openerRegistered = engineRegisterUriOpener(uriOpener)
        Log.i(
            TAG,
            "mobile backend registered=$registered opener=$openerRegistered " +
                "running=${engineIsRunning()} id=${engineInstanceId()}",
        )
        channel = MethodChannel(
            binding.binaryMessenger,
            CHANNEL,
            StandardMethodCodec.INSTANCE,
        ).apply { setMethodCallHandler(Handler()) }
    }

    override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        channel?.setMethodCallHandler(null)
        channel = null
        completePendingPermissions()
        io.shutdown()
    }

    // ---- ActivityAware --------------------------------------------------------------------

    override fun onAttachedToActivity(binding: ActivityPluginBinding) = attachActivity(binding)

    override fun onDetachedFromActivityForConfigChanges() = detachActivity()

    override fun onReattachedToActivityForConfigChanges(binding: ActivityPluginBinding) =
        attachActivity(binding)

    override fun onDetachedFromActivity() = detachActivity()

    private fun attachActivity(binding: ActivityPluginBinding) {
        detachActivity()
        activityBinding = binding
        activity = binding.activity
        binding.addRequestPermissionsResultListener(this)
    }

    private fun detachActivity() {
        activityBinding?.removeRequestPermissionsResultListener(this)
        activityBinding = null
        activity = null
        // A prompt outstanding at detach can never report back to the removed listener;
        // complete it with the current state instead of leaving Dart waiting forever.
        completePendingPermissions()
    }

    // ---- Runtime permissions -------------------------------------------------------------

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ): Boolean {
        if (requestCode != pendingCode) return false
        pendingCode = -1
        val result = pendingResult ?: return true
        pendingResult = null
        result.success(permissionState(appContext))
        return true
    }

    private fun checkPermissions(result: Result) {
        // ContextCompat.checkSelfPermission is safe off the main thread; result on main.
        io.submit {
            val state = runCatching { permissionState(appContext) }
                .getOrElse { emptyPermissionState() }
            main.post { result.success(state) }
        }
    }

    private fun requestPermissions(result: Result) {
        main.post {
            val context = appContext
            val missing = runCatching { AppPermissions.missing(context) }.getOrElse { emptyList() }
            if (missing.isEmpty()) {
                result.success(permissionState(context))
                return@post
            }
            val current = activity
            if (current == null) {
                // No foreground Activity (attached without a view, or between config
                // changes): report the honest current state without crashing.
                result.success(permissionState(context))
                return@post
            }
            if (pendingResult != null) {
                // One system prompt at a time: answer with the current state.
                result.success(permissionState(context))
                return@post
            }
            pendingCode = nextRequestCode
            nextRequestCode = if (nextRequestCode >= REQUEST_MAX) REQUEST_BASE else nextRequestCode + 1
            pendingResult = result
            try {
                ActivityCompat.requestPermissions(
                    current,
                    missing.toTypedArray(),
                    pendingCode,
                )
            } catch (e: Exception) {
                Log.w(TAG, "requestPermissions failed: ${e.message}")
                pendingCode = -1
                pendingResult = null
                result.success(permissionState(context))
            }
        }
    }

    private fun permissionState(context: Context): Map<String, Boolean> {
        val notifications = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
        return mapOf(
            "audio" to AppPermissions.hasAudioAccess(context),
            "notifications" to notifications,
        )
    }

    private fun emptyPermissionState(): Map<String, Boolean> =
        mapOf("audio" to false, "notifications" to false)

    private fun completePendingPermissions() {
        val result = pendingResult
        pendingResult = null
        pendingCode = -1
        if (result != null && ::appContext.isInitialized) {
            val state = runCatching { permissionState(appContext) }
                .getOrElse { emptyPermissionState() }
            result.success(state)
        }
    }

    private inner class Handler : MethodCallHandler {
        override fun onMethodCall(call: MethodCall, result: Result) {
            when (call.method) {
                "ensureEngine" -> ensureEngine(result)
                "refreshLibraryFeed" -> refreshLibraryFeed(result)
                "engineInstanceId" -> result.success(engineInstanceId().toLong())
                "checkPermissions" -> checkPermissions(result)
                "requestPermissions" -> requestPermissions(result)
                else -> result.notImplemented()
            }
        }

        private fun ensureEngine(result: Result) {
            // A live session must exist independent of the Activity: start the service
            // (its onCreate inits the engine with this same backend singleton). Starting
            // the service itself is a cheap binder call and stays on the caller thread.
            startService()
            // engineInit constructs the Rust runtime + coordinator: off the main thread,
            // completing the channel Result back on main (review finding).
            io.submit {
                var ok = true
                try {
                    if (!engineIsRunning()) {
                        val info = engineInit(appContext.filesDir.absolutePath, backend)
                        Log.i(TAG, "ensureEngine init: ${info.appDir} backend=${info.backend} reused=${info.reused}")
                    }
                    // WP6.4 review fix 4: scan whenever a feed is in place — including
                    // when the service already pushed it (previously this path returned
                    // false and never rescanned). The SAF walk runs here on IO.
                    if (LibraryFeedRefresher.pushIfNeeded(appContext)) {
                        runCatching { engineSend(EngineCommandU.RESCAN_LIBRARY) }
                            .onFailure { Log.w(TAG, "rescan after feed push failed: ${it.message}") }
                    }
                } catch (e: Exception) {
                    Log.e(TAG, "ensureEngine engineInit failed", e)
                    ok = false
                }
                main.post { result.success(ok) }
            }
        }

        /**
         * Every user rescan on Android: re-gather the MediaStore/SAF snapshot (permission
         * may have been granted, files added/removed since start-up), push it, then
         * Rescan through it (review fix 4). Off the main thread: the SAF walk is slow.
         */
        private fun refreshLibraryFeed(result: Result) {
            io.submit {
                val ok = LibraryFeedRefresher.refresh(appContext)
                if (ok) {
                    runCatching { engineSend(EngineCommandU.RESCAN_LIBRARY) }
                        .onFailure { Log.w(TAG, "rescan after feed refresh failed: ${it.message}") }
                }
                main.post { result.success(ok) }
            }
        }

        private fun startService() {
            runCatching {
                ContextCompat.startForegroundService(
                    appContext,
                    Intent(appContext, AzuroseMediaService::class.java),
                )
            }.onFailure { Log.w(TAG, "startForegroundService failed: ${it.message}") }
        }
    }

    private companion object {
        const val TAG = "AzurosePlatformPlugin"
        const val CHANNEL = "dev.okarin.azurose/platform"
        const val REQUEST_BASE = 0x5A50
        const val REQUEST_MAX = 0x5A7F
    }
}
