package dev.okarin.azurose.data.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * WP6.4: the opener contract Rust relies on — detached fds with the right modes, failures
 * as null (never throws across the boundary). The resolver itself needs a device; the
 * detach seam is faked.
 */
class ContentResolverOpenerTest {

    private fun opener(calls: MutableList<Pair<String, String>>, fd: Int? = 7): ContentResolverOpener {
        // The resolver is never touched: the seam replaces it wholesale.
        val opener = ContentResolverOpener(null)
        opener.detachFd = { uri, mode ->
            calls.add(uri to mode)
            fd
        }
        return opener
    }

    @Test
    fun readOpensUseReadModeAndTransferTheFd() {
        val calls = mutableListOf<Pair<String, String>>()
        assertEquals(7, opener(calls).openFd("content://tree/primary%3AMusic%2Fa.flac"))
        assertEquals(listOf("content://tree/primary%3AMusic%2Fa.flac" to "r"), calls)
    }

    @Test
    fun readOpensRefusePlainPaths() {
        val calls = mutableListOf<Pair<String, String>>()
        assertNull(opener(calls).openFd("/storage/emulated/0/Music/a.flac"))
        assertEquals(emptyList<Pair<String, String>>(), calls)
    }

    @Test
    fun writeOpensUseRwModeForContentUris() {
        val calls = mutableListOf<Pair<String, String>>()
        assertEquals(7, opener(calls).openRwFd("content://tree/x"))
        assertEquals(listOf("content://tree/x" to "rw"), calls)
    }

    @Test
    fun failuresAreNullNeverThrows() {
        val calls = mutableListOf<Pair<String, String>>()
        val throwing = opener(calls)
        throwing.detachFd = { _, _ -> throw SecurityException("grant revoked") }
        assertNull(throwing.openFd("content://tree/x"))
        assertNull(throwing.openRwFd("content://tree/x"))
        // A plain path with no resolver behind it must also degrade to null.
        assertNull(opener(calls, fd = null).openRwFd("/storage/emulated/0/Music/a.flac"))
    }
}
