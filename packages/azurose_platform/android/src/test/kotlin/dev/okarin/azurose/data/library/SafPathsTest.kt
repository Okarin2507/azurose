package dev.okarin.azurose.data.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** WP6.4: SAF logical ids are frozen (favorites/playlists key on them), so pin the rules. */
class SafPathsTest {

    @Test
    fun readableProviderIdsAreKeptUnchanged() {
        assertEquals(
            "primary:Music/Album/01.flac",
            SafPaths.logicalFile("primary:Music/Album", "primary:Music/Album/01.flac", "01.flac"),
        )
        assertEquals(
            "primary:Music/Album/01.FLAC",
            SafPaths.logicalFile("primary:", "primary:Music/Album/01.FLAC", "whatever.bin"),
        )
    }

    @Test
    fun opaqueIdsFallBackToDisplayNamePaths() {
        assertEquals(
            "tree/Music/Album/01.flac",
            SafPaths.logicalFile("tree/Music/Album", "12345", "01.flac"),
        )
        assertEquals(
            "tree/Music/Album",
            SafPaths.logicalDir("tree/Music", "Album"),
        )
    }

    @Test
    fun volumeRootTakesNoExtraSlash() {
        assertEquals("primary:Music", SafPaths.join("primary:", "Music"))
        assertEquals("primary:/Music", SafPaths.join("primary:/", "Music"))
        assertEquals("a/b", SafPaths.join("a", "b"))
    }

    @Test
    fun audioExtensionsAreCaseInsensitiveAndExtensionOnly() {
        assertTrue(SafPaths.hasAudioExtension("song.FlAc"))
        assertTrue(SafPaths.hasAudioExtension("song.dsf"))
        assertFalse(SafPaths.hasAudioExtension("cover.jpg"))
        assertFalse(SafPaths.hasAudioExtension("noextension"))
        assertFalse(SafPaths.hasAudioExtension("archive.flac.bak"))
    }
}
