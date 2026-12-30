package dev.okarin.azurose.playback.usb

import dev.okarin.azurose.playback.BackendPolicies
import dev.okarin.azurose.playback.ReplayGainStage
import dev.okarin.azurose.playback.UsbFormatKey
import dev.okarin.azurose.playback.UsbReadyAction
import dev.okarin.azurose.playback.UsbStreamFailureKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_bridge.BitPerfectKindU
import uniffi.azurose_bridge.BitPerfectReasonU
import uniffi.azurose_bridge.OutputStatusU
import uniffi.azurose_bridge.StreamInfoU
import uniffi.azurose_bridge.UsbDriverException

/**
 * Pure policy behind the bit-perfect audit (WP6.8): ReplayGain/PEQ bypass in Direct USB mode,
 * Direct-USB crossfade refusal, track-rate gating, intent retention across a fallback, and
 * classification of USB stream/disconnect errors.
 */
class UsbBitPerfectPolicyTest {

    @Test
    fun directUsbKeepsProcessorsAtUnityAndRoutesReplayGainToHardwareOnly() {
        val withHardware = BackendPolicies.replayGainStage(
            direct = true,
            hardwareVolume = true,
            gainDb = -6.0206,
        )
        assertEquals(ReplayGainStage(1f, 1f, -6.0206f), withHardware)

        // A boost also stays away from software scaling: only the DAC Feature Unit sees it.
        val boost = BackendPolicies.replayGainStage(
            direct = true,
            hardwareVolume = true,
            gainDb = 6.0206,
        )
        assertEquals(1f, boost.processorBoost, 0f)
        assertEquals(1f, boost.volumeAttenuation, 0f)
        assertEquals(6.0206f, boost.hardwareReplayGainDb)
    }

    @Test
    fun directUsbResetsHardwareReplayGainForUntaggedTracks() {
        val untagged = BackendPolicies.replayGainStage(
            direct = true,
            hardwareVolume = true,
            gainDb = null,
        )
        assertEquals(1f, untagged.processorBoost, 0f)
        assertEquals(1f, untagged.volumeAttenuation, 0f)
        // Explicit 0 dB clears the previous track's offset on the Feature Unit.
        assertEquals(0f, untagged.hardwareReplayGainDb)
    }

    @Test
    fun directUsbWithoutHardwareVolumeBypassesReplayGainEntirely() {
        val noHardware = BackendPolicies.replayGainStage(
            direct = true,
            hardwareVolume = false,
            gainDb = -9.0,
        )
        assertEquals(1f, noHardware.processorBoost, 0f)
        assertEquals(1f, noHardware.volumeAttenuation, 0f)
        assertNull(noHardware.hardwareReplayGainDb)
    }

    @Test
    fun sharedOutputUsesProcessorBoostAndVolumeAttenuation() {
        val attenuation = BackendPolicies.replayGainStage(
            direct = false,
            hardwareVolume = true,
            gainDb = -6.0206,
        )
        assertEquals(1f, attenuation.processorBoost, 0f)
        assertEquals(0.5f, attenuation.volumeAttenuation, 1e-5f)
        assertNull(attenuation.hardwareReplayGainDb)

        val boost = BackendPolicies.replayGainStage(
            direct = false,
            hardwareVolume = true,
            gainDb = 6.0206,
        )
        assertEquals(2f, boost.processorBoost, 1e-4f)
        assertEquals(1f, boost.volumeAttenuation, 0f)
        assertNull(boost.hardwareReplayGainDb)

        val off = BackendPolicies.replayGainStage(
            direct = false,
            hardwareVolume = false,
            gainDb = null,
        )
        assertEquals(ReplayGainStage(1f, 1f, null), off)
    }

    @Test
    fun leavingDirectReengagesProcessorBoostAndVolumeAttenuation() {
        // Same track, ReplayGain +6.02 dB: direct bypasses, shared re-engages the boost.
        val directBoost = BackendPolicies.replayGainStage(true, true, 6.0206)
        val sharedBoost = BackendPolicies.replayGainStage(false, true, 6.0206)
        assertEquals(1f, directBoost.processorBoost, 0f)
        assertTrue(sharedBoost.processorBoost > 1.9f)

        // Same track, ReplayGain -6.02 dB: direct bypasses, shared re-engages attenuation.
        val directCut = BackendPolicies.replayGainStage(true, false, -6.0206)
        val sharedCut = BackendPolicies.replayGainStage(false, false, -6.0206)
        assertEquals(1f, directCut.volumeAttenuation, 0f)
        assertTrue(sharedCut.volumeAttenuation < 0.51f)
        // And scaledVolume (the backend's software attenuation) follows the same curve.
        assertEquals(
            sharedCut.volumeAttenuation,
            BackendPolicies.scaledVolume(1f, -6.0206, muted = false),
            1e-5f,
        )
    }

    @Test
    fun directUsbRefusesCrossfadeEvenBeforeTrackMetadataArrives() {
        val blocked = BackendPolicies.crossfadeBlockedReason(
            direct = true,
            currentRate = 0,
            durationMs = 5_000,
        )
        assertNotNull(blocked)
        assertTrue(blocked!!.contains("direct", ignoreCase = true))
    }

    @Test
    fun crossfadePolicyBlocksDsdAndNonPositiveDurationOnSharedOutput() {
        assertNotNull(BackendPolicies.crossfadeBlockedReason(false, 2_822_400, 5_000))
        assertNotNull(BackendPolicies.crossfadeBlockedReason(false, 5_644_800, 5_000))
        assertNotNull(BackendPolicies.crossfadeBlockedReason(false, 44_100, 0))
        assertNotNull(BackendPolicies.crossfadeBlockedReason(false, 96_000, -25))
        assertNull(BackendPolicies.crossfadeBlockedReason(false, 44_100, 5_000))
        assertNull(BackendPolicies.crossfadeBlockedReason(false, 0, 5_000))
    }

    @Test
    fun directUsbIntentSurvivesStartupFallbackButLiveSharedSwitchClearsIt() {
        // Engine startup selects saved `usb-direct` (no DAC) -> preferred true; its automatic
        // fallback to `auto` is not live and must keep the preference for replug recovery.
        assertTrue(BackendPolicies.nextDirectPreference(false, requestDirect = true, live = false))
        assertTrue(BackendPolicies.nextDirectPreference(true, requestDirect = false, live = false))
        // A user-initiated switch to a shared device is live and clears the preference.
        assertFalse(BackendPolicies.nextDirectPreference(true, requestDirect = false, live = true))
        // A later direct select turns it back on.
        assertTrue(BackendPolicies.nextDirectPreference(false, requestDirect = true, live = true))
        assertFalse(BackendPolicies.nextDirectPreference(false, requestDirect = false, live = false))
    }

    @Test
    fun directUsbTrackGatingDefersUnknownRatesAndFallsBackWhenUnsupported() {
        // Shared output accepts anything; the sink/OS handles it.
        assertTrue(BackendPolicies.directUsbAllowsTrack(false, 192_000) { false })
        // Direct USB with an unknown rate defers to the sink's configure error path.
        assertTrue(BackendPolicies.directUsbAllowsTrack(true, 0) { false })
        // Supported rate is allowed; unsupported rate must fall back to shared.
        assertTrue(BackendPolicies.directUsbAllowsTrack(true, 96_000) { it == 96_000 })
        assertFalse(BackendPolicies.directUsbAllowsTrack(true, 192_000) { it == 96_000 })
    }

    @Test
    fun directUsbRetriesAfterUnsupportedRateOnlyForAnotherFormat() {
        val rejected = UsbFormatKey(192_000, 2)
        assertTrue(BackendPolicies.shouldRetryDirectUsb(true, false, 96_000, 2, rejected))
        // Same format that just failed is not retried (avoids open/claim churn per track).
        assertFalse(BackendPolicies.shouldRetryDirectUsb(true, false, 192_000, 2, rejected))
        // The rejection cache keys on (rate, channels): 96 kHz / 6ch rejected does not block
        // the supported 96 kHz / 2ch track.
        val multichannel = UsbFormatKey(96_000, 6)
        assertTrue(BackendPolicies.shouldRetryDirectUsb(true, false, 96_000, 2, multichannel))
        assertTrue(BackendPolicies.shouldRetryDirectUsb(true, false, 96_000, 0, multichannel))
        assertFalse(BackendPolicies.shouldRetryDirectUsb(true, false, 96_000, 6, multichannel))
        assertFalse(BackendPolicies.shouldRetryDirectUsb(true, true, 96_000, 2, rejected))
        assertFalse(BackendPolicies.shouldRetryDirectUsb(false, false, 96_000, 2, rejected))
        // Unknown rate waits for metadata before attempting a reopen.
        assertFalse(BackendPolicies.shouldRetryDirectUsb(true, false, 0, 2, rejected))
    }

    @Test
    fun unsupportedRateStreamErrorCachesTheFailingTrackFormat() {
        val format = UsbFormatKey(192_000, 2)
        assertEquals(
            format,
            BackendPolicies.rejectedFormatForStreamFailure(
                UsbStreamFailureKind.UnsupportedRate,
                format,
            ),
        )
        // Disconnects and backend failures must not poison the retry cache for the format.
        assertNull(
            BackendPolicies.rejectedFormatForStreamFailure(
                UsbStreamFailureKind.Disconnected,
                format,
            ),
        )
        assertNull(
            BackendPolicies.rejectedFormatForStreamFailure(
                UsbStreamFailureKind.BackendFailed,
                format,
            ),
        )
        assertNull(
            BackendPolicies.rejectedFormatForStreamFailure(
                UsbStreamFailureKind.UnsupportedRate,
                null,
            ),
        )
    }

    @Test
    fun resyncTrackChangeGuardChecksActiveRateAndChannels() {
        val supportsStereo96 = { rate: Int, channels: Int -> rate == 96_000 && channels == 2 }
        assertEquals(
            UsbReadyAction.UseUsbPlayer,
            BackendPolicies.usbReadyAction(96_000, 2, supportsStereo96),
        )
        // The track changed between the USB sync and its main-thread completion: close the
        // session instead of starting a USB player for an unsupported format.
        assertEquals(
            UsbReadyAction.CloseSession,
            BackendPolicies.usbReadyAction(96_000, 6, supportsStereo96),
        )
        assertEquals(
            UsbReadyAction.CloseSession,
            BackendPolicies.usbReadyAction(192_000, 2, supportsStereo96),
        )
        // Unknown rates still defer to the sink's configure error path.
        assertEquals(
            UsbReadyAction.UseUsbPlayer,
            BackendPolicies.usbReadyAction(0, 2, supportsStereo96),
        )
    }

    @Test
    fun dsdModeRebuildFallsBackWhenNewRouteCannotPlayTheTrack() {
        val none = { _: Int, _: Int -> false }
        assertEquals(
            UsbReadyAction.CloseSession,
            BackendPolicies.usbReadyAction(2_822_400, 2, none),
        )
        val stereoPcm = { _: Int, channels: Int -> channels == 2 }
        assertEquals(
            UsbReadyAction.UseUsbPlayer,
            BackendPolicies.usbReadyAction(2_822_400, 2, stereoPcm),
        )
        assertEquals(
            UsbReadyAction.CloseSession,
            BackendPolicies.usbReadyAction(2_822_400, 6, stereoPcm),
        )
    }

    @Test
    fun usbCloseResetsHardwareReplayGainBeforeReconnectKernel() {
        assertTrue(BackendPolicies.shouldResetUsbReplayGainBeforeClose(true, true))
        assertFalse(BackendPolicies.shouldResetUsbReplayGainBeforeClose(true, false))
        assertFalse(BackendPolicies.shouldResetUsbReplayGainBeforeClose(false, true))
        assertFalse(BackendPolicies.shouldResetUsbReplayGainBeforeClose(false, false))
    }

    @Test
    fun settingsReadsNeverClearDirectUsbPreference() {
        // A stale shared read while Direct is preferred must keep the intent.
        assertTrue(BackendPolicies.settingsDirectPreference(previous = true, audioDevice = "auto"))
        assertTrue(BackendPolicies.settingsDirectPreference(true, "alsa/hw:CARD=DAC,DEV=0"))
        // A usb-direct read arms it; only selectOutput(live = true) clears it.
        assertTrue(BackendPolicies.settingsDirectPreference(false, "usb-direct"))
        assertFalse(BackendPolicies.settingsDirectPreference(false, "auto"))
    }

    @Test
    fun usbStreamFailuresClassifyDisconnectRateAndBackendErrors() {
        assertEquals(
            UsbStreamFailureKind.UnsupportedRate,
            BackendPolicies.classifyUsbStreamFailure(
                UsbDriverException.UnsupportedRate("rate"),
                sessionOpen = true,
            ),
        )
        assertEquals(
            UsbStreamFailureKind.Disconnected,
            BackendPolicies.classifyUsbStreamFailure(
                UsbDriverException.Disconnected("unplugged"),
                sessionOpen = true,
            ),
        )
        assertEquals(
            UsbStreamFailureKind.Disconnected,
            BackendPolicies.classifyUsbStreamFailure(
                IllegalStateException("driver gone"),
                sessionOpen = false,
            ),
        )
        assertEquals(
            UsbStreamFailureKind.BackendFailed,
            BackendPolicies.classifyUsbStreamFailure(
                UsbDriverException.Failed("submit failed"),
                sessionOpen = true,
            ),
        )
        assertEquals(
            UsbStreamFailureKind.BackendFailed,
            BackendPolicies.classifyUsbStreamFailure(
                IllegalStateException("configuration failed"),
                sessionOpen = true,
            ),
        )
    }

    @Test
    fun directDacCannotAcceptAnUnsupportedRateInAnyDsdMode() {
        val supported = UsbDsdRouting.route(
            mode = UsbDsdMode.NATIVE,
            dsdRate = 2_822_400,
            channels = 2,
            dacRates = listOf(44_100, 88_200),
            pcmRateFor = { _, _ -> 88_200 },
            supports = { false },
        )
        assertTrue(supported is UsbDsdRoute.Pcm)
        // A DAC whose PCM rates cannot host a decimated DSD rate yields no route at all, so
        // UsbDacController.supportsTrack rejects the track and the player falls back.
        assertNull(
            UsbDsdRouting.route(
                mode = UsbDsdMode.NATIVE,
                dsdRate = 2_822_400,
                channels = 2,
                dacRates = listOf(32_000),
                pcmRateFor = { _, _ -> 0 },
                supports = { false },
            ),
        )
    }

    @Test
    fun bitPerfectKindsReflectDirectPcmDsdAndSharedStates() {
        assertEquals(
            BitPerfectKindU.UNKNOWN to "",
            BackendPolicies.bitPerfectFor(false, false, false),
        )
        assertEquals(
            BitPerfectKindU.DIRECT to "USB DAC (direct)",
            BackendPolicies.bitPerfectFor(true, false, false),
        )
        assertEquals(
            BitPerfectKindU.PERFECT to "Bit-perfect · USB DAC",
            BackendPolicies.bitPerfectFor(true, true, false),
        )
        assertEquals(
            BitPerfectKindU.PERFECT to "Bit-perfect · USB DAC (DSD)",
            BackendPolicies.bitPerfectFor(true, true, true),
        )
        // Any sample alteration on a direct PCM stream demotes Perfect to Direct.
        for (flags in listOf(
            Triple(true, false, false),
            Triple(false, true, false),
            Triple(false, false, true),
        )) {
            assertEquals(
                BitPerfectKindU.DIRECT,
                BackendPolicies.bitPerfectFor(
                    direct = true,
                    specActive = true,
                    dsd = false,
                    lossy = flags.first,
                    bitDepthTruncated = flags.second,
                    dsdToPcm = flags.third,
                ).first,
            )
        }
    }

    @Test
    fun bitPerfectVerdictPopulatesCodedReasonsAcrossTheBridge() {
        val lossy = BackendPolicies.bitPerfectVerdictFor(
            direct = true,
            specActive = true,
            dsd = false,
            lossy = true,
        )
        assertEquals(BitPerfectKindU.DIRECT, lossy.kind)
        assertEquals(listOf(BitPerfectReasonU.LOSSY_CODEC), lossy.reasons)

        val truncated = BackendPolicies.bitPerfectVerdictFor(
            direct = true,
            specActive = true,
            dsd = false,
            bitDepthTruncated = true,
        )
        assertEquals(listOf(BitPerfectReasonU.BIT_DEPTH_REDUCTION), truncated.reasons)

        val dsdToPcm = BackendPolicies.bitPerfectVerdictFor(
            direct = true,
            specActive = true,
            dsd = false,
            dsdToPcm = true,
        )
        assertEquals(listOf(BitPerfectReasonU.RESAMPLING), dsdToPcm.reasons)

        val combined = BackendPolicies.bitPerfectVerdictFor(
            direct = true,
            specActive = true,
            dsd = false,
            lossy = true,
            bitDepthTruncated = true,
            dsdToPcm = true,
        )
        assertEquals(
            listOf(
                BitPerfectReasonU.LOSSY_CODEC,
                BitPerfectReasonU.BIT_DEPTH_REDUCTION,
                BitPerfectReasonU.RESAMPLING,
            ),
            combined.reasons,
        )

        // Perfect/DSD-perfect/shared verdicts carry no failure reasons.
        assertTrue(
            BackendPolicies.bitPerfectVerdictFor(
                direct = true,
                specActive = true,
                dsd = false,
            ).reasons.isEmpty(),
        )
        assertTrue(
            BackendPolicies.bitPerfectVerdictFor(
                direct = true,
                specActive = true,
                dsd = true,
            ).reasons.isEmpty(),
        )
        assertTrue(
            BackendPolicies.bitPerfectVerdictFor(
                direct = false,
                specActive = false,
                dsd = false,
            ).reasons.isEmpty(),
        )

        // The generated bridge records carry the list on both status and stream info.
        val status = OutputStatusU(
            directActive = true,
            bitPerfectKind = lossy.kind,
            bitPerfectText = lossy.text,
            bitPerfectReasons = lossy.reasons,
            volumeHint = "Samples stay at 100%",
            mixerControl = null,
            bridgeNodeId = null,
            input = null,
            output = null,
        )
        assertEquals(listOf(BitPerfectReasonU.LOSSY_CODEC), status.bitPerfectReasons)

        assertEquals(
            listOf(BitPerfectReasonU.EQUALIZER),
            BackendPolicies.alterationReasonsU("EQ"),
        )
        assertEquals(
            listOf(BitPerfectReasonU.REPLAY_GAIN),
            BackendPolicies.alterationReasonsU("ReplayGain"),
        )
        assertTrue(BackendPolicies.alterationReasonsU(null).isEmpty())
        assertEquals(
            listOf(BitPerfectReasonU.EQUALIZER, BitPerfectReasonU.REPLAY_GAIN),
            BackendPolicies.sharedPathReasonsU(direct = false, peqActive = true, gainDb = -3.5),
        )
        assertTrue(
            BackendPolicies.sharedPathReasonsU(direct = true, peqActive = true, gainDb = -3.5)
                .isEmpty(),
        )
        assertTrue(
            BackendPolicies.bitPerfectVerdictFor(
                direct = true,
                specActive = false,
                dsd = false,
                lossy = false,
            ).reasons.isEmpty(),
        )
        val stream = StreamInfoU(
            input = null,
            output = null,
            alteration = "EQ",
            bitPerfectReasons = BackendPolicies.sharedPathReasonsU(
                direct = false,
                peqActive = true,
                gainDb = -3.5,
            ),
        )
        assertEquals(
            listOf(BitPerfectReasonU.EQUALIZER, BitPerfectReasonU.REPLAY_GAIN),
            stream.bitPerfectReasons,
        )
    }

    @Test
    fun directAndSharedVolumeSyncAvoidsSuddenLoudnessJumps() {
        // Phone STREAM_MUSIC at 33%, app volume at 100% -> DAC enters at 33%, never 100%.
        assertEquals(
            0.33f,
            BackendPolicies.directHardwareVolumeFromShared(0.33f, 1.0f, muted = false),
            1e-5f,
        )
        // Combined attenuation multiplies cleanly; mute always yields 0.
        assertEquals(
            0.25f,
            BackendPolicies.directHardwareVolumeFromShared(0.5f, 0.5f, muted = false),
            1e-5f,
        )
        assertEquals(
            0f,
            BackendPolicies.directHardwareVolumeFromShared(0.8f, 1.0f, muted = true),
            0f,
        )

        // Converting normalized DAC volume to Android STREAM_MUSIC steps.
        assertEquals(
            8,
            BackendPolicies.sharedSystemStreamStep(0.5f, minIndex = 0, maxIndex = 15),
        )
        // On cable unplug (falling back to phone speaker), never raise speaker above current step.
        assertEquals(
            4,
            BackendPolicies.sharedSystemStreamStep(
                targetFraction = 0.7f,
                minIndex = 0,
                maxIndex = 15,
                capToCurrentIndex = 4,
            ),
        )
        assertEquals(
            3,
            BackendPolicies.sharedSystemStreamStep(
                targetFraction = 0.2f,
                minIndex = 0,
                maxIndex = 15,
                capToCurrentIndex = 10,
            ),
        )

        // Restoring shared app scalar after leaving Direct USB.
        assertEquals(
            1.0f,
            BackendPolicies.sharedVolumeAfterLeavingDirect(
                dacVolume = 0.4f,
                preDirectAppVolume = 1.0f,
                systemVolumeSynced = true,
            ),
            0f,
        )
        assertEquals(
            0.4f,
            BackendPolicies.sharedVolumeAfterLeavingDirect(
                dacVolume = 0.4f,
                preDirectAppVolume = 1.0f,
                systemVolumeSynced = false,
            ),
            0f,
        )
    }
}
