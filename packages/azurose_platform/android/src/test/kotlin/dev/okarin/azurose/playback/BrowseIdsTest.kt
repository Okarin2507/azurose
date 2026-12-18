package dev.okarin.azurose.playback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Browse-tree id parsing (the ids Android Auto/controllers echo back to the service). */
class BrowseIdsTest {

    @Test
    fun albumRoundTrips() {
        val key = "Greatest Hits\u001fQueen"
        assertEquals(key, BrowseIds.albumKey(BrowseIds.album(key)))
        assertNull(BrowseIds.albumKey(BrowseIds.ROOT))
        assertNull(BrowseIds.albumKey(BrowseIds.track(key, 3)))
    }

    @Test
    fun trackRoundTrips() {
        val key = "A\u001fB"
        assertEquals(key to 7, BrowseIds.trackRef(BrowseIds.track(key, 7)))
        assertEquals(key to 0, BrowseIds.trackRef(BrowseIds.track(key, 0)))
    }

    @Test
    fun malformedTrackIdsAreNull() {
        assertNull(BrowseIds.trackRef("track:"))
        assertNull(BrowseIds.trackRef("track:abc:Album"))
        assertNull(BrowseIds.trackRef("track::Album"))
        assertNull(BrowseIds.trackRef("album:Album"))
        assertNull(BrowseIds.trackRef("/music/song.flac"))
        assertNull(BrowseIds.trackRef(""))
    }

    @Test
    fun trackKeyMayContainColonsAfterTheIndex() {
        // Album keys contain U+001F, never ':' splits beyond the first index separator.
        val key = "Live: At Wembley\u001fQueen"
        assertEquals(key to 2, BrowseIds.trackRef(BrowseIds.track(key, 2)))
    }

    @Test
    fun artworkUrisOfNullIsNull() {
        assertNull(ArtworkUris.of(null))
    }
}
