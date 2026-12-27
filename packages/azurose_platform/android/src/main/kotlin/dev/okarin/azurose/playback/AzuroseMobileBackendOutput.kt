package dev.okarin.azurose.playback

import dev.okarin.azurose.playback.usb.UsbStatus
import java.util.concurrent.atomic.AtomicBoolean
import uniffi.azurose_bridge.OutputChangeU
import uniffi.azurose_bridge.OutputErrorU
import uniffi.azurose_bridge.OutputInfoU
import uniffi.azurose_bridge.OutputRequestU

// Output selection, enumeration, and legacy output-id migration helpers extracted from
// AzuroseMobileBackend (CLN-20). Every method keeps the exact threading contract documented on
// AzuroseMobileBackend.

internal fun AzuroseMobileBackend.selectOutputImpl(request: OutputRequestU): OutputChangeU {
    isMuted = request.muted
    // Our own menu id is "usb-direct", now a direct id engine-side too (`OutputId::Direct`),
    // so the mode already arrives as "direct"; the id check stays as a belt-and-braces for
    // a shared-mode request that still means our DAC (see outputs()).
    val direct = request.mode == "direct" || request.id == AzuroseMobileBackend.USB_DIRECT_ID
    lastEngineVolume = request.volume.toFloat().coerceIn(0f, 1f)
    usbDirectPreferred = BackendPolicies.nextDirectPreference(
        previous = usbDirectPreferred,
        requestDirect = direct,
        live = request.live,
    )
    if (!direct) {
        // Stop the USB sink first, but hold shared playback until the DAC's exclusive claim
        // is released and the kernel driver reattached: starting system output earlier can
        // route it to a still-detached USB DAC.
        val usbCloseDone = AtomicBoolean(false)
        val swap = swapToShared(deferPlaybackUntil = usbCloseDone)
        markUsbTeardownIfLive(swap.swapped, "Leaving USB Direct")
        waitForUsbClose(reconnectKernel = true)
        usbCloseDone.set(true)
        if (swap.swapped && swap.wasPlaying) resumeSharedPlayback()
        applyVolumeToCurrentPlayer()
        return OutputChangeU(status = currentOutputStatus(), volume = null, muted = null)
    }
    val trackRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
    val trackChannels = currentDetail?.channels?.takeIf { it > 0 }
        ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
        ?: 2
    rejectedUsbFormat = null
    val syncStatus = syncUsbOffMain(trackRate, trackChannels, autoRequestPermission = true)
        ?: throw OutputErrorU.Backend("USB controller unavailable")
    if (syncStatus is UsbStatus.UnsupportedRate) {
        rejectedUsbFormat = UsbFormatKey.of(syncStatus.trackRate, trackChannels)
    }
    return when (val st = syncStatus) {
        is UsbStatus.Ready, is UsbStatus.Active -> {
            ensureUsbPlayer()
            if (usbController.hasHardwareVolume()) {
                submitUsb {
                    usbController.setHardwareVolume(
                        if (isMuted) 0f else lastEngineVolume.coerceIn(0f, 1f),
                    )
                }
            }
            OutputChangeU(status = currentOutputStatus(), volume = null, muted = null)
        }
        is UsbStatus.PermissionRequired -> throw OutputErrorU.Backend(
            "USB permission required for ${st.device}; grant it from the USB dialog",
        )
        is UsbStatus.Failed -> throw OutputErrorU.Backend(st.reason)
        is UsbStatus.UnsupportedRate -> throw OutputErrorU.Backend(
            "USB DAC cannot play ${st.trackRate} Hz",
        )
        else -> {
            // No DAC (anymore): refuse the direct request instead of silently returning a
            // shared-output success. The engine then applies its Direct startup fallback
            // (system output, setting kept) / switch notice — the same semantics as a
            // missing Direct ALSA card on desktop — and `is_direct_output` stops gating
            // crossfade/DSP for a DAC that is not actually playing.
            throw OutputErrorU.Backend("USB DAC not available")
        }
    }
}

internal fun AzuroseMobileBackend.outputsImpl(): List<OutputInfoU> {
    val list = mutableListOf(OutputInfoU(id = "auto", label = "System default", isDirect = false))
    if (usbController.hasOpenSession() || usbController.hasHardwareVolume() || dacPresent()) {
        list += OutputInfoU(id = AzuroseMobileBackend.USB_DIRECT_ID, label = "USB DAC (direct)", isDirect = true)
    }
    return list
}

internal fun AzuroseMobileBackend.savedOutputReplacementImpl(saved: String): String? {
    // `usb-direct` itself is never rewritten here: with no DAC attached, `selectOutput`
    // refuses it and the engine falls back to the system output for this session
    // (`output_override`) while preserving the saved setting for when the DAC returns.
    // Only the legacy `"usb"` spelling migrates to the current id (or `auto`).
    val dacAvailable = usbController.hasOpenSession() || dacPresent()
    return BackendPolicies.savedReplacementFor(saved, dacAvailable)
}
