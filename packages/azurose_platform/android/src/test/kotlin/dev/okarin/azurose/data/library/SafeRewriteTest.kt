package dev.okarin.azurose.data.library

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.nio.file.Files
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** WP6.4: a failed edit or write-back must never leave a damaged song behind. */
class SafeRewriteTest {

    /** In-memory rewrite target; [failWriteAfter] simulates a provider dying mid-write. */
    private class FakeTarget(initial: ByteArray, private val failWriteAfter: Int = -1) : RewriteTarget {
        var bytes: ByteArray = initial
        var writeAttempts = 0

        override fun openRead(): InputStream = ByteArrayInputStream(bytes)

        override fun openWriteTruncating(): OutputStream {
            writeAttempts++
            val failThisAttempt = failWriteAfter >= 0 && writeAttempts == 1
            val sink = ByteArrayOutputStream()
            return object : OutputStream() {
                private var written = 0

                override fun write(b: Int) {
                    if (failThisAttempt && written >= failWriteAfter) {
                        throw java.io.IOException("provider died")
                    }
                    sink.write(b)
                    written++
                }

                override fun close() {
                    // A real truncating provider commits what reached it before dying;
                    // mirror that so the restore path has something to repair.
                    bytes = sink.toByteArray()
                }
            }
        }
    }

    private fun workDir(): File = Files.createTempDirectory("safe-rewrite-test").toFile()

    @Test
    fun successfulEditReplacesTheBytesAndCleansUp() {
        val dir = workDir()
        val target = FakeTarget("original".toByteArray())
        SafeRewrite.rewrite(target, dir, "flac") { file ->
            file.writeBytes("edited".toByteArray())
        }
        assertArrayEquals("edited".toByteArray(), target.bytes)
        assertTrue("temp files cleaned up", dir.listFiles().isNullOrEmpty())
        dir.delete()
    }

    @Test
    fun failedEditLeavesTheOriginalUntouched() {
        val dir = workDir()
        val target = FakeTarget("original".toByteArray())
        val error = assertThrows(SafeRewrite.RewriteException::class.java) {
            SafeRewrite.rewrite(target, dir, "flac") { throw IllegalStateException("bad tag") }
        }
        assertTrue(error.message!!.contains("could not be edited"))
        assertArrayEquals("original".toByteArray(), target.bytes)
        assertEquals(0, target.writeAttempts)
        assertTrue(dir.listFiles().isNullOrEmpty())
        dir.delete()
    }

    @Test
    fun failedWriteBackRestoresTheOriginal() {
        val dir = workDir()
        val target = FakeTarget("original-bytes".toByteArray(), failWriteAfter = 3)
        val error = assertThrows(SafeRewrite.RewriteException::class.java) {
            SafeRewrite.rewrite(target, dir, "flac") { file ->
                file.writeBytes("much longer edited content".toByteArray())
            }
        }
        assertTrue(error.message!!.contains("original was restored"))
        assertArrayEquals("original-bytes".toByteArray(), target.bytes)
        assertTrue(dir.listFiles().isNullOrEmpty())
        dir.delete()
    }
}
