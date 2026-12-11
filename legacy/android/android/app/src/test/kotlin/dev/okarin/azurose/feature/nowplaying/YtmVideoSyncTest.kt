package dev.okarin.azurose.feature.nowplaying

import org.junit.Assert.assertEquals
import org.junit.Test

class YtmVideoSyncTest {
    @Test
    fun mapsProportionally() {
        assertEquals(120_000L, mapPosition(100_000, 200_000, 240_000))
        assertEquals(0L, mapPosition(0, 200_000, 240_000))
    }

    @Test
    fun clampsToVideoEndAtAndAfterSongEnd() {
        assertEquals(239_000L, mapPosition(200_000, 200_000, 240_000))
        assertEquals(239_000L, mapPosition(500_000, 200_000, 240_000))
    }

    @Test
    fun negativePositionBecomesZero() {
        assertEquals(0L, mapPosition(-5_000, 200_000, 240_000))
        assertEquals(0L, mapPosition(-5_000, 0, 240_000))
    }

    @Test
    fun unknownVideoDurationReturnsPositionUnchanged() {
        assertEquals(12_345L, mapPosition(12_345, 200_000, 0))
        assertEquals(12_345L, mapPosition(12_345, 200_000, -1))
        assertEquals(0L, mapPosition(-1, 200_000, 0))
    }

    @Test
    fun unknownSongDurationClampsPosition() {
        assertEquals(50_000L, mapPosition(50_000, 0, 240_000))
        assertEquals(239_000L, mapPosition(900_000, 0, 240_000))
    }

    @Test
    fun videoShorterThanOneSecondMapsToZero() {
        assertEquals(0L, mapPosition(10_000, 0, 500))
        assertEquals(0L, mapPosition(10_000, 20_000, 500))
    }
}
