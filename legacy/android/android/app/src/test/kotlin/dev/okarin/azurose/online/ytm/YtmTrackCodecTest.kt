package dev.okarin.azurose.online.ytm

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_ffi.YtmTrackInfo

class YtmTrackCodecTest {
    private fun track(
        id: String = "vid",
        art: String? = null,
        ab: String? = null,
        alb: String? = null,
        pl: String? = null,
    ) = YtmTrackInfo(
        videoId = id,
        title = "Title \"quoted\" | é",
        artist = "Artist",
        album = "Album",
        durationSecs = 215.5,
        artworkUrl = art,
        artistBrowseId = ab,
        albumBrowseId = alb,
        playlistId = pl,
    )

    @Test
    fun roundTripsFullyPopulatedTracks() {
        val list = listOf(track("a", "http://x/y.jpg", "UC1", "MPRE1", "PL1"), track("b", "u", "v", "w", "z"))
        assertEquals(list, YtmTrackCodec.decode(YtmTrackCodec.encode(list)))
    }

    @Test
    fun nullOptionalFieldsStayNull() {
        val decoded = YtmTrackCodec.decode(YtmTrackCodec.encode(listOf(track()))).single()
        assertNull(decoded.artworkUrl)
        assertNull(decoded.artistBrowseId)
        assertNull(decoded.albumBrowseId)
        assertNull(decoded.playlistId)
        assertEquals(track(), decoded)
    }

    @Test
    fun partialOptionalFieldsPreserved() {
        val t = track(ab = "UC9", pl = "PL9")
        assertEquals(listOf(t), YtmTrackCodec.decode(YtmTrackCodec.encode(listOf(t))))
    }

    @Test
    fun emptyListRoundTrips() {
        assertEquals("[]", YtmTrackCodec.encode(emptyList()))
        assertTrue(YtmTrackCodec.decode("[]").isEmpty())
    }

    @Test
    fun nullEmptyAndInvalidJsonDecodeToEmpty() {
        assertTrue(YtmTrackCodec.decode(null).isEmpty())
        assertTrue(YtmTrackCodec.decode("").isEmpty())
        assertTrue(YtmTrackCodec.decode("not json").isEmpty())
        assertTrue(YtmTrackCodec.decode("{\"v\":\"x\"}").isEmpty())
    }

    @Test
    fun nonObjectEntriesAreSkipped() {
        val good = YtmTrackCodec.encode(listOf(track("keep")))
        val goodObj = good.removePrefix("[").removeSuffix("]")
        val decoded = YtmTrackCodec.decode("[1, \"s\", null, [], $goodObj, true]")
        assertEquals(listOf("keep"), decoded.map { it.videoId })
    }

    @Test
    fun missingFieldsFallBackToDefaults() {
        val t = YtmTrackCodec.decode("[{}]").single()
        assertEquals("", t.videoId)
        assertEquals(0.0, t.durationSecs, 0.0)
        assertNull(t.artworkUrl)
    }
}
