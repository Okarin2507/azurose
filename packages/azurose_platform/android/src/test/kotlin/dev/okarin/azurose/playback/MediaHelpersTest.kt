package dev.okarin.azurose.playback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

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
        assertEquals(0f, AzuroseMobileBackend.scaledVolume(0.8f, null, muted = true))
        assertEquals(0f, AzuroseMobileBackend.scaledVolume(0.8f, -6.0, muted = true))
    }

    @Test
    fun scaledVolumeAttenuationScalesDownAndBoostPassesThrough() {
        assertEquals(0.8f, AzuroseMobileBackend.scaledVolume(0.8f, null, muted = false), 1e-6f)
        assertEquals(0.8f, AzuroseMobileBackend.scaledVolume(0.8f, 6.0, muted = false), 1e-6f)
        // -6.02 dB ≈ ×0.5, applied by player volume (the processor only boosts).
        val halved = AzuroseMobileBackend.scaledVolume(0.8f, -6.0206, muted = false)
        assertTrue("expected ≈0.4 but was $halved", kotlin.math.abs(halved - 0.4f) < 0.001f)
    }

    @Test
    fun scaledVolumeClampsEngineVolume() {
        assertEquals(1f, AzuroseMobileBackend.scaledVolume(1.7f, null, muted = false), 1e-6f)
        assertEquals(0f, AzuroseMobileBackend.scaledVolume(-0.5f, null, muted = false), 1e-6f)
    }
}
