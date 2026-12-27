package dev.okarin.azurose.data.library

import android.content.ContentResolver
import android.content.Context
import android.content.IntentSender
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Process
import android.provider.MediaStore
import java.io.File

/**
 * The Android-only half of writing tags into music files (WP6.4, from legacy `TagFileWriter`):
 * the actual edit runs in Rust (engine `TagWriter`, path backend for real files it owns and
 * the fd backend for SAF/MediaStore descriptors), but granting write access to MediaStore
 * rows is a system IntentSender only an Activity can launch (WP6.5), and resolving a file
 * path to its MediaStore row URI is what the read-write opener needs.
 */
object TagWriteAccess {
    private val NON_ALNUM = Regex("[^A-Za-z0-9]")

    /**
     * The temp-file extension for a track file NAME: a dot in a parent folder must not count.
     * Only letters and digits survive: it becomes part of a temp file name.
     */
    fun sanitizeExtension(fileName: String): String =
        File(fileName).extension.replace(NON_ALNUM, "").ifEmpty { "flac" }

    /** Paths that need a MediaStore write grant: everything except SAF logical ids (`/saf/…`). */
    internal fun writableCandidates(paths: List<String>): List<String> =
        paths.filterNot { it.startsWith("/saf/") }

    /**
     * An intent to launch (`StartIntentSenderForResult`) so the user approves editing these
     * files, or null when no approval is needed: older Android, SAF documents, or already granted.
     */
    fun writeAccessRequest(context: Context, paths: List<String>): IntentSender? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return null
        val resolver = context.contentResolver
        val missing = mediaStoreUris(resolver, writableCandidates(paths))
            .filter { uri ->
                context.checkUriPermission(
                    uri, Process.myPid(), Process.myUid(),
                    android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                ) != PackageManager.PERMISSION_GRANTED
            }
        if (missing.isEmpty()) return null
        return MediaStore.createWriteRequest(resolver, missing).intentSender
    }

    /** Batched MediaStore row lookup (`WHERE _data IN (...)`), chunked below SQLite's 999 bind limit. */
    private fun mediaStoreUris(resolver: ContentResolver, paths: List<String>): List<Uri> {
        if (paths.isEmpty()) return emptyList()
        val uris = ArrayList<Uri>(paths.size)
        for (chunk in paths.distinct().chunked(500)) {
            val placeholders = chunk.joinToString(",") { "?" }
            resolver.query(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                arrayOf(MediaStore.Audio.Media._ID),
                "${MediaStore.Audio.Media.DATA} IN ($placeholders)",
                chunk.toTypedArray(),
                null,
                null,
            )?.use { c ->
                while (c.moveToNext()) {
                    uris.add(
                        android.content.ContentUris.withAppendedId(
                            MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                            c.getLong(0),
                        ),
                    )
                }
            }
        }
        return uris
    }

    /** The MediaStore row URI for a real file path, or null when the row is not indexed. */
    fun mediaStoreUri(resolver: ContentResolver, path: String): Uri? =
        resolver.query(
            MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
            arrayOf(MediaStore.Audio.Media._ID),
            "${MediaStore.Audio.Media.DATA} = ?",
            arrayOf(path),
            null,
            null,
        )?.use { c ->
            if (c.moveToFirst()) android.content.ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, c.getLong(0)) else null
        }
}
