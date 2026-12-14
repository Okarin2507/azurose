package dev.okarin.azurose.data.library

import org.junit.Assert.assertEquals
import org.junit.Test

/** WP6.4: tag-write access helpers — extension hygiene and the SAF/path split. */
class TagWriteAccessTest {

    @Test
    fun extensionComesFromTheFileNameOnly() {
        assertEquals("flac", TagWriteAccess.sanitizeExtension("/music/my.dir/song.flac"))
        assertEquals("MP3", TagWriteAccess.sanitizeExtension("song.MP3"))
        assertEquals("ogg", TagWriteAccess.sanitizeExtension("song.ogg"))
    }

    @Test
    fun extensionDefaultsAndStripsNonAlphanumerics() {
        assertEquals("flac", TagWriteAccess.sanitizeExtension("noextension"))
        assertEquals("flac", TagWriteAccess.sanitizeExtension("/music.v1/noext"))
        assertEquals("flac", TagWriteAccess.sanitizeExtension("song."))
        assertEquals("aif", TagWriteAccess.sanitizeExtension("song.a!i f#"))
    }

    @Test
    fun safLogicalIdsNeverNeedAMediaStoreGrant() {
        assertEquals(
            listOf("/storage/emulated/0/Music/a.flac"),
            TagWriteAccess.writableCandidates(
                listOf("/saf/primary:Music/a.flac", "/storage/emulated/0/Music/a.flac"),
            ),
        )
    }
}
