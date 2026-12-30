package dev.okarin.azurose.platform

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.FileObserver
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.util.Log
import android.webkit.MimeTypeMap
import io.flutter.plugin.common.MethodChannel.Result
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Pure intent description for unit-testing picker launch fallbacks on the JVM without
 * depending on Android framework `Intent` getters (which return defaults in local unit tests).
 */
internal data class PickerIntentSpec(
    val action: String,
    val type: String?,
    val openable: Boolean,
    val allowMultiple: Boolean,
    val suggestedTitle: String?,
    val flags: Int,
) {
    fun toIntent(factory: (String) -> Intent = { Intent(it) }): Intent {
        val intent = factory(action)
        if (openable) intent.addCategory(Intent.CATEGORY_OPENABLE)
        if (type != null) intent.setType(type)
        if (allowMultiple) intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        if (suggestedTitle != null) intent.putExtra(Intent.EXTRA_TITLE, suggestedTitle)
        intent.addFlags(flags)
        return intent
    }
}

/**
 * Android document, export and SAF-folder picker for [AzurosePlatformPlugin].
 *
 * Design notes for broad OEM compatibility (Xiaomi HyperOS / MIUI, Samsung OneUI, Pixel, AOSP):
 * - Non-image imports (`playlist`, `history`, `peq`, `audio`) use the wildcard MIME type instead
 *   of narrow `EXTRA_MIME_TYPES` lists so OEM file managers (especially HyperOS / MIUI) do not
 *   grey out `.m3u8`, `.m3u`, `.jsonl`, `.apo`, `.dsf`, `.dff`, `.opus` or `.zip` files. The Rust
 *   engine and Dart callers validate extensions and contents.
 * - Never gates launch on `Intent.resolveActivity()` (which can falsely return null under
 *   Android 11+ package visibility or customized OEM ROMs). Instead tries each candidate intent
 *   with `startActivityForResult` and falls back from `ACTION_OPEN_DOCUMENT` to
 *   `ACTION_GET_CONTENT` (and from image MIME to wildcard MIME) on `ActivityNotFoundException` or
 *   `SecurityException`.
 * - Picked `content://` URIs are copied on a background IO executor into `<cacheDir>/picked_imports`
 *   with sanitized filenames, MIME/magic-byte extension recovery when providers strip extensions,
 *   and a size cap, so Rust can read them as normal local paths.
 * - Exports use `ACTION_CREATE_DOCUMENT`, hand Dart a staging path in `<cacheDir>/picked_exports`,
 *   and watch that unique staging directory with `FileObserver` (`CLOSE_WRITE | MOVED_TO`) to
 *   stream the completed file into `ContentResolver.openOutputStream(uri, "wt")` once Rust finishes.
 */
internal class AndroidDocumentPicker(
    private val contextProvider: () -> Context,
    private val activityProvider: () -> Activity?,
    private val runOnMain: (() -> Unit) -> Unit,
    private val runOnIo: (() -> Unit) -> Unit,
) {
    private sealed class PendingRequest(val requestCode: Int, val result: Result) {
        class OpenDocuments(
            val kind: String,
            val multiple: Boolean,
            result: Result,
        ) : PendingRequest(PICK_DOCUMENTS_REQUEST, result)

        class CreateExport(
            val suggestedName: String,
            result: Result,
        ) : PendingRequest(PICK_EXPORT_REQUEST, result)

        class OpenFolder(
            result: Result,
        ) : PendingRequest(PICK_FOLDER_REQUEST, result)
    }

    private var pending: PendingRequest? = null

    private val activeRelays = ConcurrentHashMap<String, ExportRelay>()
    private val schedulerLock = Any()
    private var scheduler: ScheduledExecutorService? = null

    private fun ensureScheduler(): ScheduledExecutorService = synchronized(schedulerLock) {
        scheduler ?: Executors.newSingleThreadScheduledExecutor { r ->
            Thread(r, "azurose-export-relay").apply { isDaemon = true }
        }.also { scheduler = it }
    }

    // Test seams (production defaults use the Activity and ContentResolver directly).
    internal var startIntent: (Activity, PickerIntentSpec, Int) -> Unit = { act, spec, code ->
        act.startActivityForResult(spec.toIntent(), code)
    }
    internal var extractResultUris: (Intent?) -> List<Uri> = { data -> extractUris(data) }
    internal var stageImportUris: (Context, List<Uri>, String) -> List<String> = { ctx, uris, kind ->
        stageImports(ctx, uris, kind)
    }
    internal var takePersistableFolderGrant: (Context, Uri) -> Unit = { ctx, uri ->
        persistFolderGrant(ctx, uri)
    }
    internal var prepareExportStaging: (Context, Uri, String) -> String = { ctx, uri, name ->
        startExportRelay(ctx, uri, name)
    }

    fun pickDocuments(kind: String, multiple: Boolean, result: Result) {
        val normalizedKind = kind.trim().lowercase()
        if (normalizedKind !in SUPPORTED_KINDS) {
            runOnMain {
                result.error("bad_arguments", "Unknown document kind: $kind", null)
            }
            return
        }
        val candidates = openDocumentCandidates(normalizedKind, multiple)
        launchPicker(
            request = PendingRequest.OpenDocuments(normalizedKind, multiple, result),
            candidates = candidates,
            label = "pickAndroidDocuments($normalizedKind, multiple=$multiple)",
        )
    }

    fun pickExportFile(name: String, mimeType: String, result: Result) {
        val safeName = sanitizeFileName(name, fallback = "export")
        val candidates = createDocumentCandidates(safeName, mimeType)
        launchPicker(
            request = PendingRequest.CreateExport(safeName, result),
            candidates = candidates,
            label = "pickAndroidExportFile($safeName)",
        )
    }

    fun pickMusicFolder(result: Result) {
        val candidates = openFolderCandidates()
        launchPicker(
            request = PendingRequest.OpenFolder(result),
            candidates = candidates,
            label = "pickAndroidMusicFolder",
        )
    }

    fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        if (requestCode != PICK_DOCUMENTS_REQUEST &&
            requestCode != PICK_EXPORT_REQUEST &&
            requestCode != PICK_FOLDER_REQUEST
        ) {
            return false
        }
        val current = pending
        if (current == null || current.requestCode != requestCode) {
            // A late result after a real detach was already completed.
            return true
        }
        pending = null

        if (resultCode != Activity.RESULT_OK || data == null) {
            current.result.success(emptyList<String>())
            return true
        }

        val uris = extractResultUris(data)
        if (uris.isEmpty()) {
            current.result.success(emptyList<String>())
            return true
        }

        val context = contextProvider()
        when (current) {
            is PendingRequest.OpenDocuments -> {
                val chosen = if (current.multiple) uris else listOf(uris.first())
                runOnIo {
                    val outcome = runCatching { stageImportUris(context, chosen, current.kind) }
                    runOnMain {
                        outcome.fold(
                            onSuccess = { paths ->
                                if (paths.isEmpty()) {
                                    current.result.error(
                                        "import_failed",
                                        "None of the picked files could be read.",
                                        null,
                                    )
                                } else {
                                    current.result.success(paths)
                                }
                            },
                            onFailure = { err ->
                                Log.w(TAG, "staging picked files failed: ${err.message}")
                                current.result.error(
                                    "import_failed",
                                    err.message ?: "Failed to read picked files.",
                                    null,
                                )
                            },
                        )
                    }
                }
            }

            is PendingRequest.CreateExport -> {
                val uri = uris.first()
                runOnIo {
                    val outcome = runCatching {
                        prepareExportStaging(context, uri, current.suggestedName)
                    }
                    runOnMain {
                        outcome.fold(
                            onSuccess = { path -> current.result.success(listOf(path)) },
                            onFailure = { err ->
                                Log.w(TAG, "preparing export staging failed: ${err.message}")
                                current.result.error(
                                    "export_failed",
                                    err.message ?: "Failed to prepare export destination.",
                                    null,
                                )
                            },
                        )
                    }
                }
            }

            is PendingRequest.OpenFolder -> {
                val treeUri = uris.first()
                runOnIo {
                    runCatching { takePersistableFolderGrant(context, treeUri) }
                        .onFailure { Log.w(TAG, "persist folder grant failed: ${it.message}") }
                    runOnMain {
                        current.result.success(listOf(treeUri.toString()))
                    }
                }
            }
        }
        return true
    }

    fun cancelPending() {
        val current = pending
        pending = null
        current?.result?.success(emptyList<String>())
    }

    fun dispose() {
        cancelPending()
        for (relay in activeRelays.values) {
            relay.stop()
        }
        activeRelays.clear()
        synchronized(schedulerLock) {
            scheduler?.let { runCatching { it.shutdownNow() } }
            scheduler = null
        }
    }

    private fun launchPicker(
        request: PendingRequest,
        candidates: List<PickerIntentSpec>,
        label: String,
    ) {
        runOnMain {
            if (pending != null) {
                request.result.error(
                    "picker_busy",
                    "Another file picker is already open.",
                    null,
                )
                return@runOnMain
            }
            val activity = activityProvider()
            if (activity == null) {
                request.result.error(
                    "no_presenter",
                    "No active Activity is available to present the file picker.",
                    null,
                )
                return@runOnMain
            }
            pending = request
            var lastError: Throwable? = null
            for (spec in candidates) {
                try {
                    startIntent(activity, spec, request.requestCode)
                    return@runOnMain
                } catch (e: ActivityNotFoundException) {
                    Log.w(TAG, "$label: intent ${spec.action} (${spec.type}) not found: ${e.message}")
                    lastError = e
                } catch (e: SecurityException) {
                    Log.w(TAG, "$label: intent ${spec.action} (${spec.type}) denied: ${e.message}")
                    lastError = e
                } catch (e: Exception) {
                    Log.w(TAG, "$label: intent ${spec.action} (${spec.type}) failed: ${e.message}")
                    lastError = e
                    break
                }
            }
            pending = null
            request.result.error(
                "picker_unavailable",
                lastError?.message ?: "No file picker is available on this device.",
                null,
            )
        }
    }

    private fun startExportRelay(context: Context, uri: Uri, suggestedName: String): String {
        val baseDir = File(context.cacheDir, EXPORTS_CACHE_DIR)
        sweepOldDirs(baseDir)
        val batchDir = File(baseDir, UUID.randomUUID().toString())
        if (!batchDir.mkdirs() && !batchDir.isDirectory) {
            throw IllegalStateException("Could not create export staging directory")
        }
        val targetFile = File(batchDir, sanitizeFileName(suggestedName, fallback = "export"))
        val relayId = batchDir.name
        val relay = ExportRelay(
            context = context.applicationContext,
            uri = uri,
            stagingDir = batchDir,
            targetFile = targetFile,
            runOnIo = runOnIo,
            scheduler = ensureScheduler(),
            onFinished = { activeRelays.remove(relayId) },
        )
        activeRelays[relayId] = relay
        relay.start()
        return targetFile.absolutePath
    }

    private class ExportRelay(
        private val context: Context,
        private val uri: Uri,
        private val stagingDir: File,
        private val targetFile: File,
        private val runOnIo: (() -> Unit) -> Unit,
        private val scheduler: ScheduledExecutorService,
        private val onFinished: () -> Unit,
    ) {
        private val settled = AtomicBoolean(false)
        private var observer: FileObserver? = null
        private var timeout: ScheduledFuture<*>? = null

        fun start() {
            val mask = FileObserver.CLOSE_WRITE or FileObserver.MOVED_TO
            val targetName = targetFile.name
            val obs = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                object : FileObserver(stagingDir, mask) {
                    override fun onEvent(event: Int, path: String?) {
                        handleEvent(event, path, targetName)
                    }
                }
            } else {
                @Suppress("DEPRECATION")
                object : FileObserver(stagingDir.absolutePath, mask) {
                    override fun onEvent(event: Int, path: String?) {
                        handleEvent(event, path, targetName)
                    }
                }
            }
            observer = obs
            obs.startWatching()
            timeout = scheduler.schedule({
                if (settled.compareAndSet(false, true)) {
                    Log.w(TAG, "export staging timed out without output for ${targetFile.name}")
                    cleanupObserverAndDir()
                }
            }, EXPORT_TIMEOUT_SECONDS, TimeUnit.SECONDS)
        }

        private fun handleEvent(event: Int, path: String?, targetName: String) {
            if (path != targetName) return
            if (!settled.compareAndSet(false, true)) return
            val isCloseWrite = (event and FileObserver.CLOSE_WRITE) != 0
            val delayMs = if (isCloseWrite) CLOSE_WRITE_SETTLE_MS else 0L
            scheduler.schedule({
                runOnIo {
                    commit()
                }
            }, delayMs, TimeUnit.MILLISECONDS)
        }

        private fun commit() {
            try {
                if (!targetFile.isFile) {
                    // Rust removed the file on write error; best-effort delete the empty SAF doc.
                    runCatching { DocumentsContract.deleteDocument(context.contentResolver, uri) }
                    return
                }
                val resolver = context.contentResolver
                val out: OutputStream = runCatching { resolver.openOutputStream(uri, "wt") }
                    .getOrNull()
                    ?: resolver.openOutputStream(uri, "w")
                    ?: throw IllegalStateException("Cannot open export destination URI for writing")
                out.use { dst ->
                    FileInputStream(targetFile).use { src ->
                        src.copyTo(dst, COPY_BUFFER_BYTES)
                    }
                    dst.flush()
                }
                Log.i(TAG, "export committed to SAF destination (${targetFile.length()} bytes)")
            } catch (e: Exception) {
                Log.w(TAG, "export commit to SAF URI failed: ${e.message}")
            } finally {
                cleanupObserverAndDir()
            }
        }

        fun stop() {
            settled.set(true)
            cleanupObserverAndDir()
        }

        private fun cleanupObserverAndDir() {
            timeout?.cancel(false)
            timeout = null
            runCatching { observer?.stopWatching() }
            observer = null
            runCatching { stagingDir.deleteRecursively() }
            onFinished()
        }
    }

    internal companion object {
        private const val TAG = "AzuroseDocumentPicker"
        private const val IMPORTS_CACHE_DIR = "picked_imports"
        private const val EXPORTS_CACHE_DIR = "picked_exports"
        private const val COPY_BUFFER_BYTES = 64 * 1024
        private const val MAX_IMPORT_FILE_BYTES = 512L * 1024L * 1024L
        private const val STALE_CACHE_AGE_MS = 24L * 60L * 60L * 1000L
        private const val EXPORT_TIMEOUT_SECONDS = 180L
        private const val CLOSE_WRITE_SETTLE_MS = 120L

        internal const val PICK_DOCUMENTS_REQUEST = 0x5AA0
        internal const val PICK_EXPORT_REQUEST = 0x5AA1
        internal const val PICK_FOLDER_REQUEST = 0x5AA2

        internal val SUPPORTED_KINDS = setOf("image", "playlist", "history", "peq", "audio")

        private val MIME_TO_EXT = mapOf(
            "application/zip" to "zip",
            "application/x-zip-compressed" to "zip",
            "application/x-zip" to "zip",
            "audio/x-mpegurl" to "m3u8",
            "application/vnd.apple.mpegurl" to "m3u8",
            "audio/mpegurl" to "m3u8",
            "application/x-mpegurl" to "m3u8",
            "image/jpeg" to "jpg",
            "image/jpg" to "jpg",
            "image/png" to "png",
            "image/webp" to "webp",
            "image/gif" to "gif",
            "text/csv" to "csv",
            "text/comma-separated-values" to "csv",
            "application/csv" to "csv",
            "application/x-ndjson" to "jsonl",
            "application/jsonl" to "jsonl",
            "application/ndjson" to "jsonl",
            "application/json" to "json",
            "text/plain" to "txt",
            "audio/flac" to "flac",
            "audio/x-flac" to "flac",
            "audio/mpeg" to "mp3",
            "audio/mp4" to "m4a",
            "audio/x-m4a" to "m4a",
            "audio/aac" to "m4a",
            "audio/ogg" to "ogg",
            "audio/opus" to "opus",
            "audio/wav" to "wav",
            "audio/x-wav" to "wav",
            "audio/aiff" to "aiff",
            "audio/x-aiff" to "aiff",
        )

        internal fun openDocumentCandidates(kind: String, multiple: Boolean): List<PickerIntentSpec> {
            val readFlags = Intent.FLAG_GRANT_READ_URI_PERMISSION
            return if (kind == "image") {
                listOf(
                    PickerIntentSpec(Intent.ACTION_OPEN_DOCUMENT, "image/*", true, multiple, null, readFlags),
                    PickerIntentSpec(Intent.ACTION_GET_CONTENT, "image/*", true, multiple, null, readFlags),
                    PickerIntentSpec(Intent.ACTION_OPEN_DOCUMENT, "*/*", true, multiple, null, readFlags),
                    PickerIntentSpec(Intent.ACTION_GET_CONTENT, "*/*", true, multiple, null, readFlags),
                )
            } else {
                listOf(
                    PickerIntentSpec(Intent.ACTION_OPEN_DOCUMENT, "*/*", true, multiple, null, readFlags),
                    PickerIntentSpec(Intent.ACTION_GET_CONTENT, "*/*", true, multiple, null, readFlags),
                )
            }
        }

        internal fun createDocumentCandidates(
            suggestedName: String,
            mimeType: String,
        ): List<PickerIntentSpec> {
            val writeFlags = Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                Intent.FLAG_GRANT_READ_URI_PERMISSION
            val normalizedMime = mimeType.trim().ifEmpty { "*/*" }
            return if (normalizedMime == "*/*") {
                listOf(
                    PickerIntentSpec(
                        Intent.ACTION_CREATE_DOCUMENT,
                        "*/*",
                        true,
                        false,
                        suggestedName,
                        writeFlags,
                    ),
                )
            } else {
                listOf(
                    PickerIntentSpec(
                        Intent.ACTION_CREATE_DOCUMENT,
                        normalizedMime,
                        true,
                        false,
                        suggestedName,
                        writeFlags,
                    ),
                    PickerIntentSpec(
                        Intent.ACTION_CREATE_DOCUMENT,
                        "*/*",
                        true,
                        false,
                        suggestedName,
                        writeFlags,
                    ),
                )
            }
        }

        internal fun openFolderCandidates(): List<PickerIntentSpec> = listOf(
            PickerIntentSpec(
                action = Intent.ACTION_OPEN_DOCUMENT_TREE,
                type = null,
                openable = false,
                allowMultiple = false,
                suggestedTitle = null,
                flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PREFIX_URI_PERMISSION,
            ),
        )

        internal fun extractUris(data: Intent?): List<Uri> {
            if (data == null) return emptyList()
            val clip = data.clipData
            if (clip != null && clip.itemCount > 0) {
                val unique = LinkedHashSet<Uri>(clip.itemCount)
                for (i in 0 until clip.itemCount) {
                    clip.getItemAt(i)?.uri?.let { unique.add(it) }
                }
                if (unique.isNotEmpty()) return unique.toList()
            }
            return listOfNotNull(data.data)
        }

        internal fun sanitizeFileName(raw: String?, fallback: String = "import"): String {
            val segment = raw
                ?.substringAfterLast('/')
                ?.substringAfterLast('\\')
                ?.substringAfterLast(':')
                ?.trim()
                .orEmpty()
            val cleaned = buildString(segment.length) {
                for (ch in segment) {
                    if (ch.code < 0x20 || ch.code == 0x7F || ch == '/' || ch == '\\') {
                        append('_')
                    } else {
                        append(ch)
                    }
                }
            }.trim().trimStart('.')
            val base = if (cleaned.isEmpty() || cleaned == "." || cleaned == "..") fallback else cleaned
            if (base.length <= 120) return base
            val dot = base.lastIndexOf('.')
            return if (dot > 0 && base.length - dot <= 16) {
                val ext = base.substring(dot)
                base.substring(0, 120 - ext.length) + ext
            } else {
                base.substring(0, 120)
            }
        }

        internal fun extensionForMime(mimeType: String?): String? {
            val normalized = mimeType?.substringBefore(';')?.trim()?.lowercase().orEmpty()
            if (normalized.isEmpty() || normalized == "*/*" || normalized == "application/octet-stream") {
                return null
            }
            MIME_TO_EXT[normalized]?.let { return it }
            return runCatching {
                MimeTypeMap.getSingleton()?.getExtensionFromMimeType(normalized)
            }.getOrNull()?.takeIf { it.isNotBlank() && it.length <= 10 }
        }

        internal fun hasFileExtension(name: String): Boolean {
            val dot = name.lastIndexOf('.')
            return dot > 0 && dot < name.length - 1
        }

        internal fun sniffExtensionFromMagic(header: ByteArray, length: Int): String? {
            if (length >= 4 &&
                header[0] == 0x50.toByte() &&
                header[1] == 0x4B.toByte() &&
                ((header[2] == 0x03.toByte() && header[3] == 0x04.toByte()) ||
                    (header[2] == 0x05.toByte() && header[3] == 0x06.toByte()))
            ) {
                return "zip"
            }
            if (length >= 8 &&
                header[0] == 0x89.toByte() &&
                header[1] == 0x50.toByte() &&
                header[2] == 0x4E.toByte() &&
                header[3] == 0x47.toByte()
            ) {
                return "png"
            }
            if (length >= 3 &&
                header[0] == 0xFF.toByte() &&
                header[1] == 0xD8.toByte() &&
                header[2] == 0xFF.toByte()
            ) {
                return "jpg"
            }
            if (length >= 12 &&
                header[0] == 'R'.code.toByte() &&
                header[1] == 'I'.code.toByte() &&
                header[2] == 'F'.code.toByte() &&
                header[3] == 'F'.code.toByte() &&
                header[8] == 'W'.code.toByte() &&
                header[9] == 'E'.code.toByte() &&
                header[10] == 'B'.code.toByte() &&
                header[11] == 'P'.code.toByte()
            ) {
                return "webp"
            }
            val text = String(header, 0, minOf(length, 64), Charsets.UTF_8)
                .removePrefix("\uFEFF")
                .trimStart()
            if (text.startsWith("#EXTM3U", ignoreCase = true)) {
                return "m3u8"
            }
            return null
        }

        private fun resolveDisplayName(context: Context, uri: Uri): String {
            val resolver = context.contentResolver
            val queried = runCatching {
                resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                    ?.use { cursor ->
                        val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (index >= 0 && cursor.moveToFirst()) cursor.getString(index) else null
                    }
            }.getOrNull()
            val baseName = sanitizeFileName(queried ?: uri.lastPathSegment, fallback = "import")
            if (hasFileExtension(baseName)) return baseName
            val mime = runCatching { resolver.getType(uri) }.getOrNull()
            val ext = extensionForMime(mime)
            return if (ext != null) "$baseName.$ext" else baseName
        }

        private fun stageImports(context: Context, uris: List<Uri>, kind: String): List<String> {
            val baseDir = File(context.cacheDir, IMPORTS_CACHE_DIR)
            sweepOldDirs(baseDir)
            val batchDir = File(baseDir, UUID.randomUUID().toString())
            val staged = ArrayList<String>(uris.size)
            for ((index, uri) in uris.withIndex()) {
                val itemDir = if (uris.size == 1) batchDir else File(batchDir, index.toString())
                if (!itemDir.mkdirs() && !itemDir.isDirectory) {
                    continue
                }
                val initialName = resolveDisplayName(context, uri)
                val dest = File(itemDir, initialName)
                val copied = runCatching {
                    val input = context.contentResolver.openInputStream(uri)
                        ?: throw IllegalStateException("Cannot open picked URI")
                    copyBounded(input, dest)
                }
                if (copied.isFailure) {
                    Log.w(TAG, "copying picked $kind URI failed: ${copied.exceptionOrNull()?.message}")
                    dest.delete()
                    continue
                }
                val finalFile = maybeAppendSniffedExtension(dest)
                staged.add(finalFile.absolutePath)
            }
            return staged
        }

        internal fun copyBounded(
            input: InputStream,
            dest: File,
            maxBytes: Long = MAX_IMPORT_FILE_BYTES,
        ) {
            input.use { src ->
                FileOutputStream(dest).use { dst ->
                    val buffer = ByteArray(COPY_BUFFER_BYTES)
                    var total = 0L
                    while (true) {
                        val read = src.read(buffer)
                        if (read < 0) break
                        total += read
                        if (total > maxBytes) {
                            throw IllegalStateException("Picked file exceeds maximum allowed size")
                        }
                        dst.write(buffer, 0, read)
                    }
                    dst.flush()
                }
            }
        }

        internal fun maybeAppendSniffedExtension(file: File): File {
            if (hasFileExtension(file.name)) return file
            val header = ByteArray(64)
            val read = runCatching {
                FileInputStream(file).use { it.read(header) }
            }.getOrDefault(0)
            if (read <= 0) return file
            val sniffed = sniffExtensionFromMagic(header, read) ?: return file
            val renamed = File(file.parentFile, "${file.name}.$sniffed")
            return if (file.renameTo(renamed)) renamed else file
        }

        private fun persistFolderGrant(context: Context, treeUri: Uri) {
            val rwFlags = Intent.FLAG_GRANT_READ_URI_PERMISSION or
                Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            try {
                context.contentResolver.takePersistableUriPermission(treeUri, rwFlags)
            } catch (_: SecurityException) {
                context.contentResolver.takePersistableUriPermission(
                    treeUri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION,
                )
            }
        }

        private fun sweepOldDirs(baseDir: File) {
            if (!baseDir.isDirectory) return
            val cutoff = System.currentTimeMillis() - STALE_CACHE_AGE_MS
            baseDir.listFiles()?.forEach { child ->
                if (child.lastModified() < cutoff) {
                    runCatching { child.deleteRecursively() }
                }
            }
        }
    }
}
