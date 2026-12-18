package dev.okarin.azurose.platform

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.PluginRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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

        override fun addActivityResultListener(listener: PluginRegistry.ActivityResultListener) {}
        override fun removeActivityResultListener(listener: PluginRegistry.ActivityResultListener) {}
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
}
