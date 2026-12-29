package dev.okarin.azurose.platform

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.net.JvmTestUri
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.PluginRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * WP6.5: runtime permission plumbing in [AzurosePlatformPlugin]. The Activity and
 * system permission APIs are faked through the plugin's test seams; the lifecycle
 * (config change vs real detach) is the contract under test.
 */
class AzurosePlatformPluginTest {

    private val state = mapOf<String, Boolean>("audio" to true, "notifications" to false)

    private class FakeResult : MethodChannel.Result {
        var successValue: Any? = null
        var completed = false
        override fun success(result: Any?) {
            successValue = result
            completed = true
        }

        override fun error(errorCode: String, errorMessage: String?, errorDetails: Any?) {
            completed = true
        }

        override fun notImplemented() {
            completed = true
        }
    }

    private class FakeBinding(private val activity: Activity) : ActivityPluginBinding {
        val added = mutableListOf<PluginRegistry.RequestPermissionsResultListener>()
        val removed = mutableListOf<PluginRegistry.RequestPermissionsResultListener>()
        val activityResultAdded = mutableListOf<PluginRegistry.ActivityResultListener>()
        val activityResultRemoved = mutableListOf<PluginRegistry.ActivityResultListener>()

        override fun getActivity(): Activity = activity
        override fun getLifecycle(): Any = Any()
        override fun addRequestPermissionsResultListener(
            listener: PluginRegistry.RequestPermissionsResultListener,
        ) {
            added.add(listener)
        }

        override fun removeRequestPermissionsResultListener(
            listener: PluginRegistry.RequestPermissionsResultListener,
        ) {
            removed.add(listener)
        }

        override fun addActivityResultListener(listener: PluginRegistry.ActivityResultListener) {
            activityResultAdded.add(listener)
        }

        override fun removeActivityResultListener(listener: PluginRegistry.ActivityResultListener) {
            activityResultRemoved.add(listener)
        }
        override fun addOnNewIntentListener(listener: PluginRegistry.NewIntentListener) {}
        override fun removeOnNewIntentListener(listener: PluginRegistry.NewIntentListener) {}
        override fun addOnUserLeaveHintListener(listener: PluginRegistry.UserLeaveHintListener) {}
        override fun removeOnUserLeaveHintListener(listener: PluginRegistry.UserLeaveHintListener) {}
        override fun addOnWindowFocusChangedListener(
            listener: PluginRegistry.WindowFocusChangedListener,
        ) {}

        override fun removeOnWindowFocusChangedListener(
            listener: PluginRegistry.WindowFocusChangedListener,
        ) {}

        override fun addOnSaveStateListener(
            listener: ActivityPluginBinding.OnSaveInstanceStateListener,
        ) {}

        override fun removeOnSaveStateListener(
            listener: ActivityPluginBinding.OnSaveInstanceStateListener,
        ) {}
    }

    private fun plugin(): AzurosePlatformPlugin {
        val plugin = AzurosePlatformPlugin()
        plugin.appContext = ContextWrapper(null)
        plugin.permissionStateReader = { state }
        plugin.runOnMain = { it() }
        plugin.runOnIo = { it() }
        return plugin
    }

    @Test
    fun checkPermissionsCompletesWithCurrentState() {
        val plugin = plugin()
        val result = FakeResult()
        plugin.checkPermissions(result)
        assertTrue(result.completed)
        assertEquals(state, result.successValue)
    }

    @Test
    fun requestPermissionsWithoutMissingPermissionsCompletesImmediately() {
        val plugin = plugin()
        plugin.missingPermissionsReader = { emptyList() }
        var launches = 0
        plugin.launchPermissionRequest = { _, _, _ -> launches++ }
        val result = FakeResult()
        plugin.requestPermissions(result)
        assertEquals(0, launches)
        assertTrue(result.completed)
        assertEquals(state, result.successValue)
    }

    @Test
    fun requestPermissionsWithNullActivityReportsStateWithoutPrompting() {
        val plugin = plugin()
        plugin.missingPermissionsReader = { listOf("android.permission.READ_MEDIA_AUDIO") }
        var launches = 0
        plugin.launchPermissionRequest = { _, _, _ -> launches++ }
        val result = FakeResult()
        plugin.requestPermissions(result)
        assertEquals(0, launches)
        assertTrue(result.completed)
        assertEquals(state, result.successValue)
    }

    @Test
    fun configChangeDetachAndReattachKeepsPendingResult() {
        val plugin = plugin()
        var missing = listOf("android.permission.READ_MEDIA_AUDIO")
        var launches = 0
        var requestedCode = -1
        plugin.missingPermissionsReader = { missing }
        plugin.launchPermissionRequest = { _, _, code ->
            launches++
            requestedCode = code
        }

        val first = FakeBinding(Activity())
        plugin.onAttachedToActivity(first)
        assertTrue(first.added.contains(plugin))

        val result = FakeResult()
        plugin.requestPermissions(result)
        assertEquals(1, launches)
        assertFalse(result.completed)

        plugin.onDetachedFromActivityForConfigChanges()
        assertTrue(first.removed.contains(plugin))
        assertFalse(result.completed)

        val second = FakeBinding(Activity())
        plugin.onReattachedToActivityForConfigChanges(second)
        assertTrue(second.added.contains(plugin))
        assertFalse(result.completed)

        val delivered = second.added.single()
            .onRequestPermissionsResult(requestedCode, emptyArray(), intArrayOf())
        assertTrue(delivered)
        assertTrue(result.completed)
        assertEquals(state, result.successValue)
        assertEquals(1, launches)
        // Spurious -1 callback when nothing is pending must not be consumed.
        assertFalse(plugin.onRequestPermissionsResult(-1, emptyArray(), intArrayOf()))
    }

    @Test
    fun normalDetachCompletesPendingResult() {
        val plugin = plugin()
        var launches = 0
        plugin.missingPermissionsReader = { listOf("android.permission.READ_MEDIA_AUDIO") }
        plugin.launchPermissionRequest = { _, _, _ -> launches++ }

        val binding = FakeBinding(Activity())
        plugin.onAttachedToActivity(binding)
        val result = FakeResult()
        plugin.requestPermissions(result)
        assertEquals(1, launches)
        assertFalse(result.completed)

        plugin.onDetachedFromActivity()
        assertTrue(binding.removed.contains(plugin))
        assertTrue(result.completed)
        assertEquals(state, result.successValue)
    }

    @Test
    fun pendingPromptAnswersCurrentStateInsteadOfLaunchingASecond() {
        val plugin = plugin()
        var launches = 0
        plugin.missingPermissionsReader = { listOf("android.permission.READ_MEDIA_AUDIO") }
        plugin.launchPermissionRequest = { _, _, _ -> launches++ }

        plugin.onAttachedToActivity(FakeBinding(Activity()))
        val first = FakeResult()
        plugin.requestPermissions(first)
        assertEquals(1, launches)
        assertFalse(first.completed)

        val second = FakeResult()
        plugin.requestPermissions(second)
        assertEquals(1, launches)
        assertTrue(second.completed)
        assertEquals(state, second.successValue)
    }

    @Test
    fun signInYtmWithoutActivityCompletesWithNull() {
        val plugin = plugin()
        var launches = 0
        plugin.launchYtmSignIn = { _, _ -> launches++ }
        val result = FakeResult()
        plugin.signInYtm(result)
        assertEquals(0, launches)
        assertTrue(result.completed)
        assertNull(result.successValue)
    }

    @Test
    fun signInYtmDeliversCookieHeaderAndKeepsOnePendingResult() {
        val plugin = plugin()
        val binding = FakeBinding(Activity())
        plugin.onAttachedToActivity(binding)
        assertTrue(binding.activityResultAdded.contains(plugin))

        var launches = 0
        var requestCode = -1
        plugin.launchYtmSignIn = { _, code ->
            launches++
            requestCode = code
        }
        val first = FakeResult()
        plugin.signInYtm(first)
        assertEquals(1, launches)
        assertFalse(first.completed)

        val second = FakeResult()
        plugin.signInYtm(second)
        assertEquals(1, launches)
        assertTrue(second.completed)
        assertNull(second.successValue)
        assertFalse(first.completed)

        val cookie = "SAPISID=secret; __Secure-3PAPISID=secret"
        val data = object : Intent() {
            override fun getStringExtra(name: String?): String? =
                if (name == YtmSignInActivity.EXTRA_COOKIE_HEADER) cookie else null
        }
        val listener = binding.activityResultAdded.single()
        assertFalse(listener.onActivityResult(requestCode + 1, Activity.RESULT_OK, data))
        assertTrue(listener.onActivityResult(requestCode, Activity.RESULT_OK, data))
        assertTrue(first.completed)
        assertEquals(cookie, first.successValue)

        assertTrue(plugin.onActivityResult(requestCode, Activity.RESULT_OK, data))
    }

    @Test
    fun signInYtmCancelledResultReturnsNull() {
        val plugin = plugin()
        val binding = FakeBinding(Activity())
        plugin.onAttachedToActivity(binding)
        var requestCode = -1
        plugin.launchYtmSignIn = { _, code -> requestCode = code }
        val result = FakeResult()
        plugin.signInYtm(result)
        val listener = binding.activityResultAdded.single()
        assertTrue(listener.onActivityResult(requestCode, Activity.RESULT_CANCELED, null))
        assertTrue(result.completed)
        assertNull(result.successValue)
    }

    @Test
    fun configChangeDetachKeepsPendingYtmSignIn() {
        val plugin = plugin()
        val firstBinding = FakeBinding(Activity())
        plugin.onAttachedToActivity(firstBinding)
        var requestCode = -1
        plugin.launchYtmSignIn = { _, code -> requestCode = code }
        val result = FakeResult()
        plugin.signInYtm(result)
        assertFalse(result.completed)

        plugin.onDetachedFromActivityForConfigChanges()
        assertTrue(firstBinding.activityResultRemoved.contains(plugin))
        assertFalse(result.completed)

        val secondBinding = FakeBinding(Activity())
        plugin.onReattachedToActivityForConfigChanges(secondBinding)
        assertTrue(secondBinding.activityResultAdded.contains(plugin))
        val data = object : Intent() {
            override fun getStringExtra(name: String?): String? =
                if (name == YtmSignInActivity.EXTRA_COOKIE_HEADER) "SAPISID=abc" else null
        }
        assertTrue(
            secondBinding.activityResultAdded.single()
                .onActivityResult(requestCode, Activity.RESULT_OK, data),
        )
        assertTrue(result.completed)
        assertEquals("SAPISID=abc", result.successValue)
    }

    @Test
    fun normalDetachCompletesPendingYtmSignInWithNull() {
        val plugin = plugin()
        val binding = FakeBinding(Activity())
        plugin.onAttachedToActivity(binding)
        plugin.launchYtmSignIn = { _, _ -> }
        val result = FakeResult()
        plugin.signInYtm(result)
        assertFalse(result.completed)

        plugin.onDetachedFromActivity()
        assertTrue(binding.activityResultRemoved.contains(plugin))
        assertTrue(result.completed)
        assertNull(result.successValue)
    }

    @Test
    fun ytmSignInHelpersStripWebViewMarkersAndKeepHttps() {
        val sample =
            "Mozilla/5.0 (Linux; Android 15; 25053RT47C Build/AQ3A.250101.001; wv) " +
                "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.6778.200 Mobile Safari/537.36"
        val expected =
            "Mozilla/5.0 (Linux; Android 15; 25053RT47C Build/AQ3A.250101.001) " +
                "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.6778.200 Mobile Safari/537.36"
        assertEquals(expected, YtmSignInActivity.browserUserAgent(sample))
        assertTrue(YtmSignInActivity.isHttpsNavigable("https"))
        assertTrue(YtmSignInActivity.isHttpsNavigable("HTTPS"))
        assertFalse(YtmSignInActivity.isHttpsNavigable("http"))
        assertFalse(YtmSignInActivity.isHttpsNavigable("intent"))
        assertFalse(YtmSignInActivity.isHttpsNavigable(null))
    }

    @Test
    fun attachActivityRestartsMediaServiceWhenEngineIsRunningAndServiceDied() {
        val plugin = plugin()
        var starts = 0
        var backendReady = true
        var serviceAlive = false
        var engineRunning = true
        plugin.hasBackend = { backendReady }
        plugin.isMediaServiceAlive = { serviceAlive }
        plugin.isEngineRunning = { engineRunning }
        plugin.startMediaService = { starts++ }

        plugin.onAttachedToActivity(FakeBinding(Activity()))
        assertEquals(1, starts)

        // Already alive: no redundant startService call.
        serviceAlive = true
        plugin.onReattachedToActivityForConfigChanges(FakeBinding(Activity()))
        assertEquals(1, starts)

        // Engine not running yet: wait for ensureEngine.
        serviceAlive = false
        engineRunning = false
        plugin.onAttachedToActivity(FakeBinding(Activity()))
        assertEquals(1, starts)

        // No backend attached yet: skip safely.
        engineRunning = true
        backendReady = false
        plugin.onAttachedToActivity(FakeBinding(Activity()))
        assertEquals(1, starts)
    }

    @Test
    fun documentPickerSurvivesConfigChangeAndCancelsOnRealDetach() {
        val plugin = plugin()
        val firstBinding = FakeBinding(Activity())
        plugin.onAttachedToActivity(firstBinding)
        plugin.documentPicker.startIntent = { _, _, _ -> }
        plugin.documentPicker.extractResultUris = { listOf(JvmTestUri("content://doc/1")) }
        plugin.documentPicker.stageImportUris = { _, _, _ -> listOf("/cache/backup.zip") }

        val result = FakeResult()
        plugin.documentPicker.pickDocuments("playlist", multiple = false, result = result)
        assertFalse(result.completed)

        plugin.onDetachedFromActivityForConfigChanges()
        assertFalse(result.completed)

        val secondBinding = FakeBinding(Activity())
        plugin.onReattachedToActivityForConfigChanges(secondBinding)
        assertTrue(
            secondBinding.activityResultAdded.single().onActivityResult(
                AndroidDocumentPicker.PICK_DOCUMENTS_REQUEST,
                Activity.RESULT_OK,
                Intent(),
            ),
        )
        assertTrue(result.completed)
        assertEquals(listOf("/cache/backup.zip"), result.successValue)

        val secondResult = FakeResult()
        plugin.documentPicker.pickDocuments("image", multiple = false, result = secondResult)
        assertFalse(secondResult.completed)
        plugin.onDetachedFromActivity()
        assertTrue(secondResult.completed)
        assertEquals(emptyList<String>(), secondResult.successValue)
    }
}
