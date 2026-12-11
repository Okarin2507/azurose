package dev.okarin.azurose.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class NavigationRouteTest {
    private val routes: List<Route> = listOf(
        Route.Album("artist|album"),
        Route.Artist("AC|DC"),
        Route.Playlist(PlaylistKind.Favorites),
        Route.Playlist(PlaylistKind.Custom(42L)),
        Route.Playlist(PlaylistKind.Smart(7L)),
        Route.Playlist(PlaylistKind.Custom(-1L)),
        Route.SmartEditor(0L),
        Route.SmartEditor(Long.MAX_VALUE),
        Route.TagEditor(TagTarget.Track("content://x|y/1")),
        Route.TagEditor(TagTarget.Album("a|b|c")),
        Route.YtmCollection("MPREb_abc|x"),
        Route.YtmArtist("UC123"),
    )

    @Test
    fun everyRouteRoundTrips() {
        for (r in routes) assertEquals(r, decodeRoute(encodeRoute(r)))
    }

    @Test
    fun emptyPayloadsForFreeTextRoutesRoundTrip() {
        assertEquals(Route.Album(""), decodeRoute(encodeRoute(Route.Album(""))))
        assertEquals(Route.Artist(""), decodeRoute(encodeRoute(Route.Artist(""))))
    }

    @Test
    fun unknownPrefixAndGarbageDecodeToNull() {
        assertNull(decodeRoute("nope|x"))
        assertNull(decodeRoute(""))
        assertNull(decodeRoute("garbage"))
        assertNull(decodeRoute("|album"))
    }

    @Test
    fun emptyYtmPayloadsDecodeToNull() {
        assertNull(decodeRoute("ytmcol|"))
        assertNull(decodeRoute("ytmcol"))
        assertNull(decodeRoute("ytmartist|"))
        assertNull(decodeRoute("ytmartist"))
    }

    @Test
    fun malformedStructuredPayloadsDecodeToNull() {
        assertNull(decodeRoute("playlist|bogus"))
        assertNull(decodeRoute("playlist|custom:abc"))
        assertNull(decodeRoute("playlist|smart:"))
        assertNull(decodeRoute("smart|x"))
        assertNull(decodeRoute("smart|"))
        assertNull(decodeRoute("tags|other:1"))
        assertNull(decodeRoute("tags|"))
    }

    @Test
    fun poppedRouteKeysIsPreviousMinusLive() {
        assertEquals(setOf("b"), poppedRouteKeys(setOf("a", "b"), setOf("a", "c")))
        assertEquals(emptySet<String>(), poppedRouteKeys(setOf("a"), setOf("a", "b")))
        assertEquals(setOf("a"), poppedRouteKeys(setOf("a"), emptySet()))
        assertEquals(emptySet<String>(), poppedRouteKeys(emptySet(), setOf("a")))
    }
}
