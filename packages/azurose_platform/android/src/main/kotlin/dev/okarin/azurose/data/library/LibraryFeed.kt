package dev.okarin.azurose.data.library

import android.content.Context
import android.net.Uri
import android.util.Log
import uniffi.azurose_bridge.FeedRootU
import uniffi.azurose_bridge.LibraryFeedU
import uniffi.azurose_bridge.RootStatusU
import uniffi.azurose_bridge.SettingsU
import uniffi.azurose_bridge.engineSetLibraryFeed
import uniffi.azurose_bridge.loadSettings

/**
 * Gathers the user's sources (MediaStore + granted SAF trees) into the one platform
 * snapshot the Rust engine scans (WP6.4). This is the gather half of legacy
 * `LibraryScanner`; the scan itself is the engine's job now (push the snapshot with
 * [engineSetLibraryFeed], then send the engine its Rescan command).
 *
 * Blocking: call off the main thread. [shouldContinue] is polled between SAF directories
 * so a cancelled gather stops instead of walking trees nobody will scan.
 */
object LibraryFeedGatherer {
    fun gather(
        context: Context,
        settings: SettingsU,
        shouldContinue: () -> Boolean = { true },
    ): LibraryFeedU {
        var files: List<String> = emptyList()
        var roots: List<String> = emptyList()
        if (settings.androidUseMediaStore) {
            MediaStoreSource.query(context)?.let {
                files = it.files
                roots = it.roots
            }
        }

        val trees = ArrayList<SafSource.Tree?>()
        for (tree in settings.androidSafTrees) {
            if (!shouldContinue()) {
                trees.add(null)
                continue
            }
            trees.add(SafSource.walk(context, Uri.parse(tree), shouldContinue))
        }
        return buildFeed(files, roots, trees)
    }

    /**
     * Maps gathered parts to the wire snapshot: a successful MediaStore query contributes
     * its volume roots as `Complete`; each walked SAF tree contributes its documents and
     * its root as `Complete`. A tree that could not be walked (`null` — revoked grant,
     * cancelled gather) contributes nothing, so its tracks are kept, never pruned (the
     * legacy rule, and core's root-evidence contract).
     */
    internal fun buildFeed(
        files: List<String>,
        roots: List<String>,
        trees: List<SafSource.Tree?>,
    ): LibraryFeedU {
        val feedRoots = roots.map { FeedRootU(root = it, status = RootStatusU.COMPLETE) }
        val safFiles = ArrayList<uniffi.azurose_bridge.SafDocumentU>()
        val safRoots = ArrayList<FeedRootU>()
        for (tree in trees) {
            if (tree == null) continue
            safFiles += tree.documents
            safRoots += FeedRootU(root = tree.rootDocumentId, status = RootStatusU.COMPLETE)
        }
        return LibraryFeedU(
            files = files,
            roots = feedRoots,
            safFiles = safFiles,
            safRoots = safRoots,
        )
    }
}

/**
 * Pushes gathered snapshots into the engine (WP6.4 review fix 4: the first version pushed
 * once per process, so a permission granted later — or files added since start-up — never
 * reached a Rescan, and a service-first start left `ensureEngine` without a rescan).
 *
 * [pushIfNeeded] gathers only when nothing was pushed yet (the service-only start path);
 * [refresh] always re-gathers (every user rescan goes through it via the plugin's
 * `refreshLibraryFeed` channel method, then the caller sends Rescan). Both report whether
 * a feed is in place afterwards, so callers rescan whenever one is.
 * Blocking: call off the main thread.
 */
object LibraryFeedRefresher {
    private const val TAG = "AzuroseLibraryFeed"
    private val lock = Any()
    @Volatile private var sent = false

    fun invalidate() {
        sent = false
    }

    /** Gathers+pushes only if nothing is in place yet; returns whether a feed is pushed. */
    fun pushIfNeeded(context: Context): Boolean = synchronized(lock) {
        if (sent) return true
        val pushed = gatherAndPush(context)
        if (pushed) sent = true
        pushed
    }

    /** Re-gathers and pushes unconditionally; true when a fresh feed is in place. */
    fun refresh(context: Context): Boolean = synchronized(lock) {
        val pushed = gatherAndPush(context)
        if (pushed) sent = true
        pushed
    }

    private fun gatherAndPush(context: Context): Boolean = try {
        val settings = loadSettings()
        val feed = LibraryFeedGatherer.gather(context, settings)
        engineSetLibraryFeed(feed)
        Log.i(
            TAG,
            "library feed pushed: files=${feed.files.size} roots=${feed.roots.size} " +
                "safFiles=${feed.safFiles.size} safRoots=${feed.safRoots.size}",
        )
        true
    } catch (e: Exception) {
        Log.w(TAG, "library feed refresh failed: ${e.message}")
        false
    }
}
