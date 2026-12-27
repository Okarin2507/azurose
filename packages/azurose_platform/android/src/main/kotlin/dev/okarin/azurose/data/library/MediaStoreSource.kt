package dev.okarin.azurose.data.library

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.provider.MediaStore
import androidx.core.content.ContextCompat

/** Audio files that `MediaStore` indexes on shared storage, as real filesystem paths. Ported (WP6.4). */
object MediaStoreSource {
    class Result(
        /** `MediaStore.Audio.Media.DATA` paths of music files. */
        val files: List<String>,
        /** Volume roots (`/storage/emulated/0`, `/storage/XXXX-XXXX`): authoritative for "missing" detection. */
        val roots: List<String>,
    )

    /** `READ_MEDIA_AUDIO` on API 33+, `READ_EXTERNAL_STORAGE` before. */
    fun requiredPermission(): String =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_AUDIO
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }

    fun hasPermission(context: Context): Boolean =
        ContextCompat.checkSelfPermission(context, requiredPermission()) ==
            PackageManager.PERMISSION_GRANTED

    /** Returns null when the permission is missing or the query failed (never report "everything is gone"). */
    fun query(context: Context): Result? {
        if (!hasPermission(context)) return null
        val files = ArrayList<String>()
        try {
            context.contentResolver.query(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                arrayOf(MediaStore.Audio.Media.DATA),
                // Skips ringtones, alarms, notifications, recordings and podcasts.
                "${MediaStore.Audio.Media.IS_MUSIC} != 0",
                null,
                null,
            )?.use { cursor ->
                val col = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DATA)
                while (cursor.moveToNext()) {
                    cursor.getString(col)?.takeIf { it.isNotEmpty() }?.let(files::add)
                }
            } ?: return null
        } catch (_: Exception) {
            return null
        }
        val merged = (files + queryDsdFiles(context)).distinct()
        return Result(merged, volumeRoots(context))
    }

    /**
     * DSF / DFF files: MediaStore often does not classify them as audio (unknown MIME type), so they
     * are looked up by name in the generic files table. Best effort: a failure yields nothing.
     */
    private fun queryDsdFiles(context: Context): List<String> {
        val dsd = ArrayList<String>()
        try {
            context.contentResolver.query(
                MediaStore.Files.getContentUri("external"),
                arrayOf(MediaStore.Files.FileColumns.DATA),
                // SQLite LIKE is ASCII case-insensitive by default; omitting LOWER() avoids
                // per-row case conversion and string allocations on large external file tables.
                "${MediaStore.Files.FileColumns.DATA} LIKE ? OR " +
                    "${MediaStore.Files.FileColumns.DATA} LIKE ?",
                arrayOf("%.dsf", "%.dff"),
                null,
            )?.use { cursor ->
                val col = cursor.getColumnIndexOrThrow(MediaStore.Files.FileColumns.DATA)
                while (cursor.moveToNext()) {
                    cursor.getString(col)?.takeIf { it.isNotEmpty() }?.let(dsd::add)
                }
            }
        } catch (_: Exception) {
            // Some devices restrict the files table: the regular audio query still stands.
        }
        return dsd
    }

    private fun volumeRoots(context: Context): List<String> =
        volumeRootsFromPaths(context.getExternalFilesDirs(null).map { it?.absolutePath })

    /**
     * Volume roots (`/storage/emulated/0`, `/storage/XXXX-XXXX`) cut out of app-specific external
     * dirs (`/storage/emulated/0/Android/data/<pkg>/files`): everything before `/Android/`.
     * Pure, so the mapping is unit-testable without a device.
     */
    internal fun volumeRootsFromPaths(paths: List<String?>): List<String> =
        paths.filterNotNull()
            .mapNotNull { path ->
                val idx = path.indexOf("/Android/")
                if (idx > 0) path.substring(0, idx) else null
            }
            .distinct()
}
