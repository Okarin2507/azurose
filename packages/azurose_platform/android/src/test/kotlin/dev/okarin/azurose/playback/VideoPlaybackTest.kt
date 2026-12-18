package dev.okarin.azurose.playback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * WP10.4: video output state transitions in [VideoOutputController] (the logic behind the
 * backend's enableVideo/disableVideo/supportsVideo hooks) and the pure `StreamWithVideo`
 * source split that drives Media3's MergingMediaSource.
 */
class VideoPlaybackTest {

    @Test
    fun videoOutputControllerTracksEnableDisableAndSupportsVideo() {
        val attached = mutableListOf<String>()
        var detached = 0
        val controller = VideoOutputController<String>(
            attach = { attached += it },
            detach = { detached++ },
        )
        assertTrue(controller.supportsVideo())
        assertFalse(controller.enabled)

        // A surface arriving before enableVideo is stored but not attached until enabled.
        val surface = "producer-surface-1"
        controller.setSurface(surface)
        assertTrue(attached.isEmpty())
        assertFalse(controller.enabled)

        controller.enable(720)
        assertTrue(controller.enabled)
        assertEquals(720, controller.maxHeight)
        assertEquals(listOf<String>(surface), attached)

        controller.disable()
        assertFalse(controller.enabled)
        assertEquals(1, detached)

        controller.enable(1080)
        assertEquals(2, attached.size)
        assertEquals(1080, controller.maxHeight)

        controller.setSurface(null)
        assertNull(controller.surface)
        assertEquals(2, detached)

        controller.setSurface(surface)
        assertEquals(3, attached.size)
        controller.reset()
        assertFalse(controller.enabled)
        assertNull(controller.surface)
        assertEquals(0, controller.maxHeight)
    }

    @Test
    fun streamWithVideoSplitsAdaptivePairsAndKeepsMuxedStreamsSingle() {
        assertEquals(
            listOf("https://v.example/video", "https://v.example/audio"),
            videoStreamParts("https://v.example/video", "https://v.example/audio"),
        )
        // A muxed stream (same URL) stays one source, never merged with itself.
        assertEquals(
            listOf("https://v.example/muxed"),
            videoStreamParts("https://v.example/muxed", "https://v.example/muxed"),
        )
        assertEquals(
            listOf("https://v.example/video"),
            videoStreamParts("https://v.example/video", ""),
        )
        assertEquals(
            listOf("https://v.example/audio"),
            videoStreamParts("", "https://v.example/audio"),
        )
        assertEquals(emptyList<String>(), videoStreamParts("", "   "))
    }

    @Test
    fun videoStreamTagKeepsBothAdaptiveUrlsForPlayerRebuilds() {
        val parts = videoStreamParts("https://v.example/v", "https://v.example/a")
        val tag = VideoStreamTag(parts)
        assertEquals(listOf("https://v.example/v", "https://v.example/a"), tag.parts)
    }
}
