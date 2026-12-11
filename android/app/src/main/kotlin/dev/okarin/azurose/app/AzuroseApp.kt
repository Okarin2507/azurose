package dev.okarin.azurose.app

import android.app.Application
import uniffi.azurose_ffi.AzuroseEngine
import uniffi.azurose_ffi.PlayerEngine

class AzuroseApp : Application() {
    /**
     * Single Rust engine for the whole process (library, scanning, collections, settings). Opening
     * the library is disk work: it is built on first use (thread-safe) and warmed up in the
     * background from [onCreate], so process start does not wait for it.
     */
    val engine: AzuroseEngine by lazy {
        // The constructor points the Rust core at the app-private data dir (`Context.filesDir`).
        AzuroseEngine(filesDir.absolutePath)
    }

    /** The play queue, play counting and session persistence (shares the engine's library). */
    val player: PlayerEngine by lazy { PlayerEngine(engine) }

    override fun onCreate() {
        super.onCreate()
        dev.okarin.azurose.playback.ArtworkUris.init(this)
        dev.okarin.azurose.online.ytm.Ytm.init(this)
        warmUpEngine()
        sweepStaleTagCache()
    }

    /** Opens the Rust library off the main thread. A failure here resurfaces on the first real use. */
    private fun warmUpEngine() {
        Thread(
            {
                try {
                    engine
                    player
                } catch (_: Throwable) {
                    // `lazy` does not cache a failure: the first caller on the main thread retries it.
                }
            },
            "engine-warmup",
        ).apply {
            isDaemon = true
            start()
        }
    }

    /** Cleans up orphaned temp covers/edits older than 24 h left by a prior process kill. */
    private fun sweepStaleTagCache() {
        val dir = cacheDir
        Thread(
            {
                val cutoffMs = System.currentTimeMillis() - 86_400_000L
                // Tag covers, online cover picks, playlist cover picks and half-written *.tmp copies.
                dir.listFiles { f ->
                    f.isFile && (
                        f.name.startsWith("tag-cover-") ||
                            f.name.startsWith("online-cover-") ||
                            f.name.startsWith("playlist-cover-") ||
                            f.name.endsWith(".tmp")
                        )
                }?.forEach { if (it.lastModified() < cutoffMs) it.delete() }
                java.io.File(dir, "tag-edit").listFiles()
                    ?.forEach { if (it.lastModified() < cutoffMs) it.deleteRecursively() }
                // Listening-history import staging (copied SAF documents, unpacked export ZIPs).
                java.io.File(dir, "listen-import").takeIf { it.lastModified() < cutoffMs }?.deleteRecursively()
            },
            "tag-cache-sweep",
        ).apply {
            isDaemon = true
            priority = Thread.MIN_PRIORITY
            start()
        }
    }
}
