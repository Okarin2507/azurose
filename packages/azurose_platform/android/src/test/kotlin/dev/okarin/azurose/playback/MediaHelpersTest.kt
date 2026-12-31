package dev.okarin.azurose.playback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_bridge.SnapshotU
import uniffi.azurose_bridge.UsbHardwareVolumeDto

/**
 * Pure helpers behind the WP6.2 review fixes: browse paging (album children must slice in
 * the same stored order `onGetItem`/`onSetMediaItems` index into) and the backend's
 * volume/mute scaling (mute must survive load/swap/volume changes).
 */
class MediaHelpersTest {

    private val items = (0 until 10).toList()

    @Test
    fun pagedSliceSlicesInOrder() {
        assertEquals(listOf(0, 1, 2), pagedSlice(items, page = 0, pageSize = 3))
        assertEquals(listOf(3, 4, 5), pagedSlice(items, page = 1, pageSize = 3))
        assertEquals(listOf(9), pagedSlice(items, page = 3, pageSize = 3))
        assertEquals(3, pageStartIndex(page = 1, pageSize = 3, size = items.size))
    }

    @Test
    fun pagedSlicePastTheEndIsEmptyNotCrashing() {
        assertEquals(emptyList<Int>(), pagedSlice(items, page = 99, pageSize = 3))
        assertEquals(items.size, pageStartIndex(page = 99, pageSize = 3, size = items.size))
    }

    @Test
    fun pagedSliceInvalidPagingIsEmpty() {
        assertEquals(emptyList<Int>(), pagedSlice(items, page = -1, pageSize = 3))
        assertEquals(emptyList<Int>(), pagedSlice(items, page = 0, pageSize = 0))
        assertEquals(0, pageStartIndex(page = -1, pageSize = 3, size = items.size))
    }

    @Test
    fun pagedSliceHugePageSizeDoesNotOverflow() {
        // Controllers commonly pass Int.MAX_VALUE; page*pageSize must not wrap negative.
        assertEquals(items, pagedSlice(items, page = 0, pageSize = Int.MAX_VALUE))
        assertEquals(emptyList<Int>(), pagedSlice(items, page = 2, pageSize = Int.MAX_VALUE))
    }

    @Test
    fun scaledVolumeMuteIsAlwaysZero() {
        assertEquals(0f, BackendPolicies.scaledVolume(0.8f, null, muted = true))
        assertEquals(0f, BackendPolicies.scaledVolume(0.8f, -6.0, muted = true))
    }

    @Test
    fun scaledVolumeAttenuationScalesDownAndBoostPassesThrough() {
        assertEquals(0.8f, BackendPolicies.scaledVolume(0.8f, null, muted = false), 1e-6f)
        assertEquals(0.8f, BackendPolicies.scaledVolume(0.8f, 6.0, muted = false), 1e-6f)
        // -6.02 dB ≈ ×0.5, applied by player volume (the processor only boosts).
        val halved = BackendPolicies.scaledVolume(0.8f, -6.0206, muted = false)
        assertTrue("expected ≈0.4 but was $halved", kotlin.math.abs(halved - 0.4f) < 0.001f)
    }

    @Test
    fun scaledVolumeClampsEngineVolume() {
        assertEquals(1f, BackendPolicies.scaledVolume(1.7f, null, muted = false), 1e-6f)
        assertEquals(0f, BackendPolicies.scaledVolume(-0.5f, null, muted = false), 1e-6f)
    }

    private fun testSnapshot(
        currentKey: String? = "ytm:dQw4w9WgXcQ",
        currentTitle: String = "Stream Song",
        playing: Boolean = false,
        durationS: Double = 213.5,
    ): SnapshotU = SnapshotU(
        seq = 1u,
        currentKey = currentKey,
        currentTitle = currentTitle,
        playing = playing,
        positionS = 0.0,
        durationS = durationS,
        buffering = false,
        shuffle = false,
        repeatMode = "off",
        canNext = true,
        canPrevious = true,
        queueRevision = 1u,
        playNextLen = 0u,
        playNextPos = 0u,
        volume = 1.0,
        muted = false,
        isDirect = false,
        bitPerfectKind = "unknown",
        libraryGeneration = 1u,
        albumCount = 0u,
        trackCount = 0u,
    )

    @Test
    fun mediaServiceRestartGuardStartsOnlyWhenAliveFalseAndNotReleased() {
        assertTrue(BackendPolicies.shouldStartMediaServiceForPlayback(released = false, mediaServiceAlive = false))
        assertFalse(BackendPolicies.shouldStartMediaServiceForPlayback(released = false, mediaServiceAlive = true))
        assertFalse(BackendPolicies.shouldStartMediaServiceForPlayback(released = true, mediaServiceAlive = false))
    }

    @Test
    fun resumeEngineOnPlayOnlyTriggersForEmptyTimelineWithPausedRestoredTrack() {
        val paused = testSnapshot(playing = false)
        val playing = testSnapshot(playing = true)
        val empty = testSnapshot(currentKey = null, playing = false)

        assertTrue(AzurosePlayer.shouldResumeEngineOnPlay(playWhenReady = true, mediaItemCount = 0, snapshot = paused))
        assertFalse(AzurosePlayer.shouldResumeEngineOnPlay(playWhenReady = false, mediaItemCount = 0, snapshot = paused))
        assertFalse(AzurosePlayer.shouldResumeEngineOnPlay(playWhenReady = true, mediaItemCount = 1, snapshot = paused))
        assertFalse(AzurosePlayer.shouldResumeEngineOnPlay(playWhenReady = true, mediaItemCount = 0, snapshot = playing))
        assertFalse(AzurosePlayer.shouldResumeEngineOnPlay(playWhenReady = true, mediaItemCount = 0, snapshot = empty))
        assertFalse(AzurosePlayer.shouldResumeEngineOnPlay(playWhenReady = true, mediaItemCount = 0, snapshot = null))
    }

    @Test
    fun fallbackMediaMetadataPopulatesTitleAndDurationWhenSnapshotMatchesKey() {
        val snap = testSnapshot(currentKey = "ytm:abc12345678", currentTitle = "Night Call", durationS = 195.0)
        val meta = BackendPolicies.fallbackMediaMetadata("ytm:abc12345678", snap)
        assertNotNull(meta)
        assertEquals("Night Call", meta!!.title.toString())
        assertEquals(195_000L, meta.durationMs)

        assertNull(BackendPolicies.fallbackMediaMetadata("ytm:other000000", snap))
        assertNull(BackendPolicies.fallbackMediaMetadata("ytm:abc12345678", testSnapshot(currentKey = "ytm:abc12345678", currentTitle = "   ")))
    }

    @Test
    fun sessionStateProjectionIgnoresUnrelatedSnapshotFieldsAndQuantizesUsbVolumeTo32Steps() {
        val base = testSnapshot(currentKey = "ytm:a", currentTitle = "A", playing = false, durationS = 100.0)
        val unrelatedChange = base.copy(
            seq = 2u,
            currentKey = "ytm:b",
            currentTitle = "B",
            playing = true,
            positionS = 42.0,
            buffering = true,
            trackCount = 99u,
        )
        assertEquals(
            SessionStateProjection.from(base, usbDirect = false, usbVolume = null),
            SessionStateProjection.from(unrelatedChange, usbDirect = false, usbVolume = null),
        )

        // Changing any of the 4 session-exposed snapshot fields or nullability changes the projection.
        assertNotEquals(
            SessionStateProjection.from(base, usbDirect = false, usbVolume = null),
            SessionStateProjection.from(base.copy(shuffle = true), usbDirect = false, usbVolume = null),
        )
        assertNotEquals(
            SessionStateProjection.from(base, usbDirect = false, usbVolume = null),
            SessionStateProjection.from(base.copy(repeatMode = "all"), usbDirect = false, usbVolume = null),
        )
        assertNotEquals(
            SessionStateProjection.from(base, usbDirect = false, usbVolume = null),
            SessionStateProjection.from(base.copy(canNext = false), usbDirect = false, usbVolume = null),
        )
        assertNotEquals(
            SessionStateProjection.from(base, usbDirect = false, usbVolume = null),
            SessionStateProjection.from(null, usbDirect = false, usbVolume = null),
        )

        // USB volume quantizes to AzurosePlayer.USB_VOLUME_STEPS (32) and only applies when usbDirect.
        val v1 = UsbHardwareVolumeDto(userDb = -10f, replayGainDb = 0f, currentDb = -10f, normalized = 0.500f)
        val v1SameStep = UsbHardwareVolumeDto(userDb = -9.9f, replayGainDb = 0f, currentDb = -9.9f, normalized = 0.505f)
        val v2NextStep = UsbHardwareVolumeDto(userDb = -8f, replayGainDb = 0f, currentDb = -8f, normalized = 0.55f)
        assertEquals(
            SessionStateProjection.from(base, usbDirect = true, usbVolume = v1),
            SessionStateProjection.from(base, usbDirect = true, usbVolume = v1SameStep),
        )
        assertEquals(16, SessionStateProjection.from(base, usbDirect = true, usbVolume = v1).usbVolumeStep)
        assertNotEquals(
            SessionStateProjection.from(base, usbDirect = true, usbVolume = v1),
            SessionStateProjection.from(base, usbDirect = true, usbVolume = v2NextStep),
        )
        // Shared output ignores USB hardware volume even if non-null.
        assertNull(SessionStateProjection.from(base, usbDirect = false, usbVolume = v1).usbVolumeStep)
        assertNotEquals(
            SessionStateProjection.from(base, usbDirect = false, usbVolume = v1),
            SessionStateProjection.from(base, usbDirect = true, usbVolume = v1),
        )
    }

    @Test
    @androidx.media3.common.util.UnstableApi
    fun playerFactoryLoadControlTrimsColdStartForSharedAndUsbOutputs() {
        assertEquals(250, PlayerFactory.SHARED_STREAM_BUFFER_FOR_PLAYBACK_MS)
        assertEquals(1_000, PlayerFactory.SHARED_STREAM_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS)
        assertTrue(
            PlayerFactory.SHARED_STREAM_MIN_BUFFER_MS >=
                PlayerFactory.SHARED_STREAM_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS,
        )
        assertTrue(PlayerFactory.SHARED_STREAM_MAX_BUFFER_MS >= PlayerFactory.SHARED_STREAM_MIN_BUFFER_MS)

        assertEquals(500, PlayerFactory.USB_STREAM_BUFFER_FOR_PLAYBACK_MS)
        assertEquals(1_500, PlayerFactory.USB_STREAM_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS)
        assertTrue(
            PlayerFactory.SHARED_STREAM_MIN_BUFFER_MS >=
                PlayerFactory.USB_STREAM_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS,
        )

        assertNotNull(PlayerFactory.buildLoadControl(isUsbDirect = false))
        assertNotNull(PlayerFactory.buildLoadControl(isUsbDirect = true))
    }
}
