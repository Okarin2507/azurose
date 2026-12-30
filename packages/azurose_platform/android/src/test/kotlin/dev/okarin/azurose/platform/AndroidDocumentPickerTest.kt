package dev.okarin.azurose.platform

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ContextWrapper
import android.content.Intent
import android.net.JvmTestUri
import io.flutter.plugin.common.MethodChannel
import java.io.ByteArrayInputStream
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * Unit tests for [AndroidDocumentPicker]: OEM/HyperOS intent fallbacks, lifecycle
 * survival across configuration changes, filename sanitization, MIME/magic-byte extension
 * recovery, and bounded staging copies.
 */
class AndroidDocumentPickerTest {

    private class FakeResult : MethodChannel.Result {
        var successValue: Any? = null
        var errorCode: String? = null
        var errorMessage: String? = null
        var completed = false

        override fun success(result: Any?) {
            successValue = result
            completed = true
        }

        override fun error(errorCode: String, errorMessage: String?, errorDetails: Any?) {
            this.errorCode = errorCode
            this.errorMessage = errorMessage
            completed = true
        }

        override fun notImplemented() {
            completed = true
        }
    }

    private fun picker(activity: Activity? = Activity()): AndroidDocumentPicker =
        AndroidDocumentPicker(
            contextProvider = { ContextWrapper(null) },
            activityProvider = { activity },
            runOnMain = { it() },
            runOnIo = { it() },
        )

    @Test
    fun openDocumentCandidatesUseBroadMimeForNonImagesAndFallbackToGetContent() {
        for (kind in listOf("playlist", "history", "peq", "audio")) {
            val candidates = AndroidDocumentPicker.openDocumentCandidates(kind, multiple = true)
            assertEquals(2, candidates.size)
            assertEquals(Intent.ACTION_OPEN_DOCUMENT, candidates[0].action)
            assertEquals("*/*", candidates[0].type)
            assertTrue(candidates[0].allowMultiple)
            assertEquals(Intent.ACTION_GET_CONTENT, candidates[1].action)
            assertEquals("*/*", candidates[1].type)
            assertTrue(candidates[1].allowMultiple)
        }

        val imageCandidates = AndroidDocumentPicker.openDocumentCandidates("image", multiple = false)
        assertEquals(4, imageCandidates.size)
        assertEquals(Intent.ACTION_OPEN_DOCUMENT, imageCandidates[0].action)
        assertEquals("image/*", imageCandidates[0].type)
        assertEquals(Intent.ACTION_GET_CONTENT, imageCandidates[1].action)
        assertEquals("image/*", imageCandidates[1].type)
        assertEquals(Intent.ACTION_OPEN_DOCUMENT, imageCandidates[2].action)
        assertEquals("*/*", imageCandidates[2].type)
        assertEquals(Intent.ACTION_GET_CONTENT, imageCandidates[3].action)
        assertEquals("*/*", imageCandidates[3].type)
    }

    @Test
    fun createDocumentCandidatesIncludeWildcardFallback() {
        val candidates = AndroidDocumentPicker.createDocumentCandidates(
            "azurose-backup.zip",
            "application/zip",
        )
        assertEquals(2, candidates.size)
        assertEquals(Intent.ACTION_CREATE_DOCUMENT, candidates[0].action)
        assertEquals("application/zip", candidates[0].type)
        assertEquals("azurose-backup.zip", candidates[0].suggestedTitle)
        assertEquals(Intent.ACTION_CREATE_DOCUMENT, candidates[1].action)
        assertEquals("*/*", candidates[1].type)
    }

    @Test
    fun toIntentAppliesTypeFlagsCategoriesAndExtrasWithoutShadowing() {
        var recordedAction: String? = null
        var recordedType: String? = null
        var recordedFlags = 0
        val recordedCategories = mutableListOf<String>()
        val recordedBooleans = mutableMapOf<String, Boolean>()
        val recordedStrings = mutableMapOf<String, String?>()

        val spec = PickerIntentSpec(
            action = Intent.ACTION_CREATE_DOCUMENT,
            type = "application/zip",
            openable = true,
            allowMultiple = true,
            suggestedTitle = "azurose-backup.zip",
            flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
        )
        spec.toIntent { act ->
            recordedAction = act
            object : Intent() {
                override fun addCategory(category: String): Intent {
                    recordedCategories.add(category)
                    return this
                }

                override fun setType(type: String?): Intent {
                    recordedType = type
                    return this
                }

                override fun putExtra(name: String, value: Boolean): Intent {
                    recordedBooleans[name] = value
                    return this
                }

                override fun putExtra(name: String, value: String?): Intent {
                    recordedStrings[name] = value
                    return this
                }

                override fun addFlags(flags: Int): Intent {
                    recordedFlags = recordedFlags or flags
                    return this
                }
            }
        }

        assertEquals(Intent.ACTION_CREATE_DOCUMENT, recordedAction)
        assertEquals("application/zip", recordedType)
        assertEquals(listOf(Intent.CATEGORY_OPENABLE), recordedCategories)
        assertEquals(true, recordedBooleans[Intent.EXTRA_ALLOW_MULTIPLE])
        assertEquals("azurose-backup.zip", recordedStrings[Intent.EXTRA_TITLE])
        assertEquals(
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
            recordedFlags,
        )
    }

    @Test
    fun pickDocumentsFallsBackWhenOpenDocumentIsMissingOnOemRom() {
        val picker = picker()
        val tried = mutableListOf<PickerIntentSpec>()
        picker.startIntent = { _, spec, _ ->
            tried.add(spec)
            if (spec.action == Intent.ACTION_OPEN_DOCUMENT) {
                throw ActivityNotFoundException("DocumentsUI disabled")
            }
        }
        val fakeUri = JvmTestUri("content://oem/file/1")
        picker.extractResultUris = { listOf(fakeUri) }
        picker.stageImportUris = { _, uris, kind ->
            assertEquals("playlist", kind)
            assertEquals(1, uris.size)
            listOf("/cache/picked_imports/1/backup.zip")
        }

        val result = FakeResult()
        picker.pickDocuments("playlist", multiple = false, result = result)
        assertFalse(result.completed)
        assertEquals(2, tried.size)
        assertEquals(Intent.ACTION_OPEN_DOCUMENT, tried[0].action)
        assertEquals(Intent.ACTION_GET_CONTENT, tried[1].action)

        val handled = picker.onActivityResult(
            AndroidDocumentPicker.PICK_DOCUMENTS_REQUEST,
            Activity.RESULT_OK,
            Intent(),
        )
        assertTrue(handled)
        assertTrue(result.completed)
        assertEquals(listOf("/cache/picked_imports/1/backup.zip"), result.successValue)
    }

    @Test
    fun pickDocumentsReportsPickerUnavailableWhenAllCandidatesFail() {
        val picker = picker()
        picker.startIntent = { _, _, _ -> throw ActivityNotFoundException("none") }
        val result = FakeResult()
        picker.pickDocuments("playlist", multiple = false, result = result)
        assertTrue(result.completed)
        assertEquals("picker_unavailable", result.errorCode)
    }

    @Test
    fun pickDocumentsHandlesNoPresenterBusyAndUnknownKind() {
        val noActPicker = picker(activity = null)
        val noActResult = FakeResult()
        noActPicker.pickDocuments("image", multiple = false, result = noActResult)
        assertEquals("no_presenter", noActResult.errorCode)

        val p = picker()
        p.startIntent = { _, _, _ -> }
        val badKind = FakeResult()
        p.pickDocuments("unknown", multiple = false, result = badKind)
        assertEquals("bad_arguments", badKind.errorCode)

        val first = FakeResult()
        p.pickDocuments("history", multiple = true, result = first)
        assertFalse(first.completed)

        val second = FakeResult()
        p.pickDocuments("history", multiple = true, result = second)
        assertTrue(second.completed)
        assertEquals("picker_busy", second.errorCode)

        p.cancelPending()
        assertTrue(first.completed)
        assertEquals(emptyList<String>(), first.successValue)
    }

    @Test
    fun pickExportFileAndMusicFolderCompleteCleanly() {
        val p = picker()
        p.startIntent = { _, _, _ -> }
        val fakeUri = JvmTestUri("content://tree/music")
        p.extractResultUris = { listOf(fakeUri) }
        p.prepareExportStaging = { _, _, name -> "/cache/picked_exports/u/$name" }

        val exportResult = FakeResult()
        p.pickExportFile("azurose-backup.zip", "application/zip", exportResult)
        assertTrue(
            p.onActivityResult(
                AndroidDocumentPicker.PICK_EXPORT_REQUEST,
                Activity.RESULT_OK,
                Intent(),
            ),
        )
        assertEquals(listOf("/cache/picked_exports/u/azurose-backup.zip"), exportResult.successValue)

        var grantTaken = false
        p.takePersistableFolderGrant = { _, _ -> grantTaken = true }
        val folderResult = FakeResult()
        p.pickMusicFolder(folderResult)
        assertTrue(
            p.onActivityResult(
                AndroidDocumentPicker.PICK_FOLDER_REQUEST,
                Activity.RESULT_OK,
                Intent(),
            ),
        )
        assertTrue(grantTaken)
        assertEquals(listOf("content://tree/music"), folderResult.successValue)
    }

    @Test
    fun sanitizeFileNameStripsTraversalAndPreservesExtension() {
        assertEquals("backup.zip", AndroidDocumentPicker.sanitizeFileName("primary:Download/backup.zip"))
        assertEquals("passwd", AndroidDocumentPicker.sanitizeFileName("../../etc/passwd"))
        assertEquals("import", AndroidDocumentPicker.sanitizeFileName("..."))
        assertEquals("import", AndroidDocumentPicker.sanitizeFileName(null))
        val longName = "a".repeat(150) + ".m3u8"
        val sanitized = AndroidDocumentPicker.sanitizeFileName(longName)
        assertTrue(sanitized.length <= 120)
        assertTrue(sanitized.endsWith(".m3u8"))
    }

    @Test
    fun extensionForMimeAndMagicSniffingRecoverMissingExtensions() {
        assertEquals("zip", AndroidDocumentPicker.extensionForMime("application/zip"))
        assertEquals("m3u8", AndroidDocumentPicker.extensionForMime("audio/x-mpegurl; charset=utf-8"))
        assertEquals("jpg", AndroidDocumentPicker.extensionForMime("image/jpeg"))
        assertEquals("csv", AndroidDocumentPicker.extensionForMime("text/csv"))
        assertEquals("jsonl", AndroidDocumentPicker.extensionForMime("application/x-ndjson"))
        assertNull(AndroidDocumentPicker.extensionForMime("application/octet-stream"))
        assertNull(AndroidDocumentPicker.extensionForMime("*/*"))

        val zipBytes = byteArrayOf(0x50, 0x4B, 0x03, 0x04, 0x14, 0x00)
        assertEquals("zip", AndroidDocumentPicker.sniffExtensionFromMagic(zipBytes, zipBytes.size))
        val m3uBytes = "\uFEFF#EXTM3U\n#EXTINF:123,Song\n".toByteArray(Charsets.UTF_8)
        assertEquals("m3u8", AndroidDocumentPicker.sniffExtensionFromMagic(m3uBytes, m3uBytes.size))
        val pngBytes = byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A)
        assertEquals("png", AndroidDocumentPicker.sniffExtensionFromMagic(pngBytes, pngBytes.size))
        val jpgBytes = byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte(), 0xE0.toByte())
        assertEquals("jpg", AndroidDocumentPicker.sniffExtensionFromMagic(jpgBytes, jpgBytes.size))

        val dir = Files.createTempDirectory("azurose-picker-test").toFile()
        try {
            val rawFile = File(dir, "azurose-backup")
            rawFile.writeBytes(zipBytes)
            val renamed = AndroidDocumentPicker.maybeAppendSniffedExtension(rawFile)
            assertEquals("azurose-backup.zip", renamed.name)
            assertTrue(renamed.isFile)

            val boundedTarget = File(dir, "bounded.bin")
            AndroidDocumentPicker.copyBounded(
                ByteArrayInputStream(ByteArray(32) { 1 }),
                boundedTarget,
                maxBytes = 64,
            )
            assertEquals(32L, boundedTarget.length())

            val overLimit = File(dir, "too-big.bin")
            try {
                AndroidDocumentPicker.copyBounded(
                    ByteArrayInputStream(ByteArray(128) { 1 }),
                    overLimit,
                    maxBytes = 64,
                )
                fail("expected size limit failure")
            } catch (_: IllegalStateException) {
                // expected
            }
        } finally {
            dir.deleteRecursively()
        }
    }
}
