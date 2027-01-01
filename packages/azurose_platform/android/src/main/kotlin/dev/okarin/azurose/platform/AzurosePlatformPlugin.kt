package dev.okarin.azurose.platform

import android.Manifest
import android.app.Activity
import android.app.WallpaperManager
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
    PluginRegistry.RequestPermissionsResultListener,
    PluginRegistry.ActivityResultListener {
    private var channel: MethodChannel? = null
    private lateinit var backend: AzuroseMobileBackend
    // Kept alive for the process: the Rust side holds the foreign callback (WP6.4).
    private lateinit var uriOpener: ContentResolverOpener
    internal lateinit var appContext: Context
    private val main: android.os.Handler by lazy {
        android.os.Handler(Looper.getMainLooper())
    }
    private val io: java.util.concurrent.ExecutorService by lazy {
        Executors.newSingleThreadExecutor { r ->
            Thread(r, "azurose-plugin-io").apply { isDaemon = true }
        }
    }

    // Test seams (same defaults in production): permission lookup, prompt launch and
    // the main/IO dispatchers. Unit tests replace them with synchronous fakes.
    internal var permissionStateReader: (Context) -> Map<String, Boolean> = {
        permissionState(it)
    }
    internal var missingPermissionsReader: (Context) -> List<String> = {
        AppPermissions.missing(it)
    }
    internal var launchPermissionRequest: (Activity, Array<String>, Int) -> Unit = {
            activity,
            permissions,
            requestCode,
        ->
        ActivityCompat.requestPermissions(activity, permissions, requestCode)
    }
    internal var runOnMain: (() -> Unit) -> Unit = { task -> main.post(task) }
    internal var runOnIo: (() -> Unit) -> Unit = { task -> io.execute(task) }
    internal var launchYtmSignIn: (Activity, Int) -> Unit = { activity, requestCode ->
        activity.startActivityForResult(YtmSignInActivity.intent(activity), requestCode)
    }
    internal var hasBackend: () -> Boolean = { ::backend.isInitialized }
    internal var isEngineRunning: () -> Boolean = { engineIsRunning() }
    internal var isMediaServiceAlive: () -> Boolean = {
        ::backend.isInitialized && backend.mediaServiceAlive
    }
    internal var startMediaService: () -> Unit = {
        // Use startService (not startForegroundService): ensureEngine/attachActivity run
        // while the Activity is foreground, and Media3's MediaNotificationManager only calls
        // startForeground() once playback starts — calling startForegroundService() while
        // idle triggers ForegroundServiceDidNotStartInTimeException after ~10 s.
        runCatching {
            appContext.startService(
                Intent(appContext, AzuroseMediaService::class.java),
            )
        }.onFailure { Log.w(TAG, "startService failed: ${it.message}") }
    }

    // ActivityAware: only a live reference while attached; removed on detach/config changes.
    private var activityBinding: ActivityPluginBinding? = null
    private var activity: Activity? = null
    private var nextRequestCode = REQUEST_BASE
    private var pendingCode = -1
    private var pendingResult: Result? = null
    private var pendingYtmSignIn: Result? = null
    internal val documentPicker: AndroidDocumentPicker by lazy {
        AndroidDocumentPicker(
            contextProvider = { appContext },
            activityProvider = { activity },
            runOnMain = { task -> runOnMain(task) },
            runOnIo = { task -> runOnIo(task) },
        )
    }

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
        completePendingYtmSignIn()
        documentPicker.dispose()
        io.shutdown()
    }

    // ---- ActivityAware --------------------------------------------------------------------

    override fun onAttachedToActivity(binding: ActivityPluginBinding) = attachActivity(binding)

    // Configuration changes tear the Activity down and recreate it under the same plugin
    // instance; keep a pending system permission prompt alive and re-register its listener
    // on the new binding. Only a real detach/engine teardown answers the Dart caller.
    override fun onDetachedFromActivityForConfigChanges() = detachActivity(completePending = false)

    override fun onReattachedToActivityForConfigChanges(binding: ActivityPluginBinding) =
        attachActivity(binding)

    override fun onDetachedFromActivity() = detachActivity(completePending = true)

    private fun attachActivity(binding: ActivityPluginBinding) {
        releaseActivity()
        activityBinding = binding
        activity = binding.activity
        binding.addRequestPermissionsResultListener(this)
        binding.addActivityResultListener(this)
        ensureMediaServiceIfEngineRunning()
    }

    /**
     * Re-starts [AzuroseMediaService] when the Activity returns to foreground after the OS
     * stopped the idle background service, so headset controls and notifications work before
     * the user even taps Play in the UI.
     */
    internal fun ensureMediaServiceIfEngineRunning() {
        if (!hasBackend() || isMediaServiceAlive()) return
        if (runCatching { isEngineRunning() }.getOrDefault(false)) {
            startMediaService()
        }
    }

    private fun detachActivity(completePending: Boolean) {
        releaseActivity()
        if (completePending) {
            // A prompt outstanding at a real detach can never report back to the removed
            // listener; complete it with the current state instead of leaving Dart waiting.
            completePendingPermissions()
            completePendingYtmSignIn()
            documentPicker.cancelPending()
        }
    }

    private fun releaseActivity() {
        activityBinding?.removeRequestPermissionsResultListener(this)
        activityBinding?.removeActivityResultListener(this)
        activityBinding = null
        activity = null
    }

    // ---- YouTube Music embedded WebView sign-in (WP10.2c) ---------------------------------

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        if (documentPicker.onActivityResult(requestCode, resultCode, data)) {
            return true
        }
        if (requestCode != YTM_SIGN_IN_REQUEST) return false
        val result = pendingYtmSignIn
        if (result == null) {
            // A late result after a real detach was already answered with null.
            return true
        }
        pendingYtmSignIn = null
        val cookie = if (resultCode == Activity.RESULT_OK) {
            data?.getStringExtra(YtmSignInActivity.EXTRA_COOKIE_HEADER)
                ?.takeIf { it.isNotBlank() }
        } else {
            null
        }
        result.success(cookie)
        return true
    }

    internal fun signInYtm(result: Result) {
        runOnMain {
            if (pendingYtmSignIn != null) {
                // One embedded sign-in at a time: answer the second call with null (cancel).
                result.success(null)
                return@runOnMain
            }
            val current = activity
            if (current == null) {
                // No foreground Activity: report a cancelled sign-in without crashing.
                result.success(null)
                return@runOnMain
            }
            pendingYtmSignIn = result
            try {
                launchYtmSignIn(current, YTM_SIGN_IN_REQUEST)
            } catch (e: Exception) {
                Log.w(TAG, "signInYtm failed: ${e.message}")
                pendingYtmSignIn = null
                result.success(null)
            }
        }
    }

    private fun completePendingYtmSignIn() {
        val result = pendingYtmSignIn
        pendingYtmSignIn = null
        result?.success(null)
    }

    // ---- Runtime permissions -------------------------------------------------------------

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ): Boolean {
        if (pendingCode < 0 || requestCode != pendingCode) return false
        pendingCode = -1
        val result = pendingResult ?: return true
        pendingResult = null
        result.success(readPermissionState())
        return true
    }

    internal fun checkPermissions(result: Result) {
        // ContextCompat.checkSelfPermission is safe off the main thread; result on main.
        runOnIo {
            val state = runCatching { readPermissionState() }
                .getOrElse { emptyPermissionState() }
            runOnMain { result.success(state) }
        }
    }

    internal fun requestPermissions(result: Result) {
        runOnMain {
            val context = appContext
            val missing = runCatching { missingPermissionsReader(context) }
                .getOrElse { emptyList() }
            if (missing.isEmpty()) {
                result.success(readPermissionState())
                return@runOnMain
            }
            val current = activity
            if (current == null) {
                // No foreground Activity (attached without a view, or between config
                // changes): report the honest current state without crashing.
                result.success(readPermissionState())
                return@runOnMain
            }
            if (pendingResult != null) {
                // One system prompt at a time: answer with the current state.
                result.success(readPermissionState())
                return@runOnMain
            }
            pendingCode = nextRequestCode
            nextRequestCode = if (nextRequestCode >= REQUEST_MAX) REQUEST_BASE else nextRequestCode + 1
            pendingResult = result
            try {
                launchPermissionRequest(current, missing.toTypedArray(), pendingCode)
            } catch (e: Exception) {
                Log.w(TAG, "requestPermissions failed: ${e.message}")
                pendingCode = -1
                pendingResult = null
                result.success(readPermissionState())
            }
        }
    }

    private fun readPermissionState(): Map<String, Boolean> {
        if (!::appContext.isInitialized) return emptyPermissionState()
        return runCatching { permissionStateReader(appContext) }
            .getOrElse { emptyPermissionState() }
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
        if (result != null) {
            result.success(readPermissionState())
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
                "getWallpaperAccentColor" -> getWallpaperAccentColor(result)
                "signInYtm" -> signInYtm(result)
                "pickAndroidDocuments" -> {
                    val kind = call.argument<String>("kind")
                    val multiple = call.argument<Boolean>("multiple") ?: false
                    if (kind.isNullOrBlank()) {
                        result.error("bad_arguments", "Missing document kind.", null)
                    } else {
                        documentPicker.pickDocuments(kind, multiple, result)
                    }
                }
                "pickAndroidExportFile" -> {
                    val name = call.argument<String>("name")
                    val mimeType = call.argument<String>("mimeType") ?: "*/*"
                    if (name.isNullOrBlank()) {
                        result.error("bad_arguments", "Missing export file name.", null)
                    } else {
                        documentPicker.pickExportFile(name, mimeType, result)
                    }
                }
                "pickAndroidMusicFolder" -> documentPicker.pickMusicFolder(result)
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
            runOnIo {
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
                runOnMain { result.success(ok) }
            }
        }

        /**
         * Every user rescan on Android: re-gather the MediaStore/SAF snapshot (permission
         * may have been granted, files added/removed since start-up), push it, then
         * Rescan through it (review fix 4). Off the main thread: the SAF walk is slow.
         */
        private fun refreshLibraryFeed(result: Result) {
            runOnIo {
                val ok = LibraryFeedRefresher.refresh(appContext)
                if (ok) {
                    runCatching { engineSend(EngineCommandU.RESCAN_LIBRARY) }
                        .onFailure { Log.w(TAG, "rescan after feed refresh failed: ${it.message}") }
                }
                runOnMain { result.success(ok) }
            }
        }

        private fun startService() {
            startMediaService()
        }

        private fun getWallpaperAccentColor(result: Result) {
            val activeContext = activity ?: if (::appContext.isInitialized) appContext else null
            runOnIo {
                val color = activeContext?.let { readWallpaperAccentColor(it) }
                runOnMain { result.success(color) }
            }
        }

        private fun readWallpaperAccentColor(context: Context): Int? {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                runCatching {
                    return ContextCompat.getColor(
                        context,
                        android.R.color.system_accent1_500,
                    ) and 0x00FFFFFF
                }
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
                runCatching {
                    val colors = WallpaperManager.getInstance(context)
                        .getWallpaperColors(WallpaperManager.FLAG_SYSTEM)
                    val argb = colors?.primaryColor?.toArgb()
                    if (argb != null) {
                        return argb and 0x00FFFFFF
                    }
                }
            }
            return null
        }
    }

    private companion object {
        const val TAG = "AzurosePlatformPlugin"
        const val CHANNEL = "dev.okarin.azurose/platform"
        const val REQUEST_BASE = 0x5A50
        const val REQUEST_MAX = 0x5A7F
        internal const val YTM_SIGN_IN_REQUEST = 0x5A90
    }
}
