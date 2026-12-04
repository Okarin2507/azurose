package dev.okarin.rustygrade.storage

import java.io.File
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.rustygrade_ffi.ArtistInfo
import uniffi.rustygrade_ffi.artistPicturePath
import uniffi.rustygrade_ffi.artistPictureRecentMisses
import uniffi.rustygrade_ffi.clearArtistPictureMisses
import uniffi.rustygrade_ffi.recordArtistPictureMiss
import uniffi.rustygrade_ffi.saveArtistPicture

/**
 * Fetches and caches artist pictures from the enabled services (mirrors Linux `artist_art.rs`):
 * - Checks disk via [artistPicturePath] off the UI thread.
 * - Skips artists with a recent miss ([artistPictureRecentMisses], 30-day retry).
 * - Runs up to [WORKERS] concurrent coroutines draining a shared queue where on-screen and
 *   currently opened artists are moved to the front.
 * - Three consecutive network errors stop the queue until [retryFailed] is called (e.g. tapping
 *   the Artists tab again or enabling a service).
 * - Widening the enabled sources or entering a new key clears misses, bumps [epoch], and re-queries
 *   artists that earlier services had nothing for.
 */
class ArtistPictureManager(private val scope: CoroutineScope) {
    private data class JobItem(val key: String, val name: String)

    private val lock = Mutex()
    private val knownArtists = LinkedHashMap<String, String>()
    private val checkedKeys = HashSet<String>()
    private val diskCheckedKeys = HashSet<String>()
    private val queue = ArrayDeque<JobItem>()
    private val queuedKeys = HashSet<String>()
    private val inFlightKeys = HashSet<String>()
    private val retryJobs = LinkedHashMap<String, String>()
    private var activeWorkers = 0

    private val epoch = AtomicLong(0L)
    private var currentSources = ArtistSources()
    private var initializedSources = false

    private val _paths = MutableStateFlow<Map<String, String>>(emptyMap())
    /** Resolved `pictureKey -> absolute file path` for artists whose picture is on disk. */
    val paths: StateFlow<Map<String, String>> = _paths

    /**
     * Applies updated artist-picture sources from Settings. If the new sources widen what can be
     * queried (a service turned on or a new/changed key), cached misses are cleared, [epoch] bumps,
     * and artists whose disk check completed without finding a picture are re-queued immediately.
     */
    fun updateSources(sources: ArtistSources) {
        scope.launch(Dispatchers.IO) {
            val widened = lock.withLock {
                val prev = currentSources
                val wasInit = initializedSources
                currentSources = sources
                initializedSources = true
                if (!wasInit) {
                    false
                } else if (sources.widens(prev)) {
                    epoch.incrementAndGet()
                    true
                } else {
                    if (!sources.anyReady()) drainQueueToRetryLocked()
                    false
                }
            }
            if (widened) {
                runCatching { clearArtistPictureMisses() }
                lock.withLock {
                    val foundKeys = _paths.value.keys
                    retryJobs.clear()
                    for ((key, name) in knownArtists) {
                        if (key !in diskCheckedKeys || key in foundKeys || LookupNormalize.isGenericArtist(name)) continue
                        if (key !in queuedKeys && key !in inFlightKeys) {
                            queue.addLast(JobItem(key, name))
                            queuedKeys += key
                        }
                    }
                }
                startWorkersIfNeeded()
            }
        }
    }

    /** Ensures disk check + background fetch for [artists], prioritizing [prioritizeKeys] first. */
    fun ensureArtists(
        artists: List<ArtistInfo>,
        sources: ArtistSources,
        prioritizeKeys: List<String> = emptyList(),
    ) {
        if (artists.isEmpty()) return
        scope.launch(Dispatchers.IO) {
            val unchecked = lock.withLock {
                if (!initializedSources) {
                    currentSources = sources
                    initializedSources = true
                }
                val out = ArrayList<JobItem>()
                for (a in artists) {
                    knownArtists[a.pictureKey] = a.name
                    if (checkedKeys.add(a.pictureKey)) {
                        out += JobItem(a.pictureKey, a.name)
                    }
                }
                out
            }
            if (unchecked.isNotEmpty()) {
                checkAndEnqueue(unchecked)
            }
            if (prioritizeKeys.isNotEmpty()) {
                prioritizeNow(prioritizeKeys)
            }
            startWorkersIfNeeded()
        }
    }

    /** Ensures a single artist (e.g. an opened artist detail page) is checked and fetched first. */
    fun ensureArtist(key: String, name: String, sources: ArtistSources) {
        scope.launch(Dispatchers.IO) {
            val needCheck = lock.withLock {
                if (!initializedSources) {
                    currentSources = sources
                    initializedSources = true
                }
                knownArtists[key] = name
                checkedKeys.add(key)
            }
            if (needCheck) {
                checkAndEnqueue(listOf(JobItem(key, name)))
            } else {
                lock.withLock {
                    val waiting = retryJobs.remove(key)
                    if (waiting != null && currentSources.anyReady() && key !in queuedKeys && key !in inFlightKeys) {
                        queue.addFirst(JobItem(key, waiting))
                        queuedKeys += key
                    }
                }
            }
            prioritizeNow(listOf(key))
            startWorkersIfNeeded()
        }
    }

    /** Moves [keys] to the front of the pending queue in order (visible rows go first). */
    fun prioritize(keys: List<String>) {
        if (keys.isEmpty()) return
        scope.launch(Dispatchers.IO) {
            prioritizeNow(keys)
        }
    }

    /** Moves any previously failed / deferred jobs back into the queue and restarts workers. */
    fun retryFailed(sources: ArtistSources) {
        scope.launch(Dispatchers.IO) {
            val ready = lock.withLock {
                if (!initializedSources) {
                    currentSources = sources
                    initializedSources = true
                }
                if (!currentSources.anyReady()) {
                    false
                } else {
                    for ((key, name) in retryJobs) {
                        if (key !in queuedKeys && key !in inFlightKeys && key !in _paths.value) {
                            queue.addLast(JobItem(key, name))
                            queuedKeys += key
                        }
                    }
                    retryJobs.clear()
                    true
                }
            }
            if (ready) startWorkersIfNeeded()
        }
    }

    private suspend fun checkAndEnqueue(jobs: List<JobItem>) {
        val found = HashMap<String, String>()
        val missing = ArrayList<JobItem>()
        for (job in jobs) {
            val path = runCatching { artistPicturePath(job.key) }.getOrNull()
            if (path != null && File(path).isFile) {
                found[job.key] = path
            } else if (!LookupNormalize.isGenericArtist(job.name)) {
                missing += job
            }
        }
        if (found.isNotEmpty()) {
            publishPaths(found)
        }
        if (missing.isEmpty()) {
            lock.withLock { jobs.forEach { diskCheckedKeys += it.key } }
            return
        }

        val checkEpoch = epoch.get()
        val recentMisses = runCatching {
            artistPictureRecentMisses(missing.map { it.key }).toHashSet()
        }.getOrDefault(emptySet())

        lock.withLock {
            jobs.forEach { diskCheckedKeys += it.key }
            val widenedSince = epoch.get() != checkEpoch
            val ready = currentSources.anyReady()
            for (job in missing) {
                if (!widenedSince && job.key in recentMisses) continue
                if (!ready) {
                    retryJobs[job.key] = job.name
                } else if (job.key !in queuedKeys && job.key !in inFlightKeys) {
                    queue.addLast(job)
                    queuedKeys += job.key
                }
            }
        }
    }

    private suspend fun prioritizeNow(keys: List<String>) {
        val wanted = keys.toHashSet()
        lock.withLock {
            if (queue.isEmpty()) return
            val front = ArrayList<JobItem>()
            val rest = ArrayList<JobItem>()
            for (job in queue) {
                if (job.key in wanted) front += job else rest += job
            }
            if (front.isEmpty()) return
            queue.clear()
            val byKey = front.associateBy { it.key }
            for (k in keys) {
                byKey[k]?.let { queue.addLast(it) }
            }
            for (job in rest) queue.addLast(job)
        }
    }

    private suspend fun startWorkersIfNeeded() {
        val toStart = lock.withLock {
            if (!currentSources.anyReady()) return
            val need = minOf(WORKERS, queue.size) - activeWorkers
            if (need <= 0) 0 else {
                activeWorkers += need
                need
            }
        }
        repeat(toStart) {
            scope.launch(Dispatchers.IO) { runWorker() }
        }
    }

    private suspend fun runWorker() {
        var consecutiveErrors = 0
        var lastEpoch = epoch.get()
        try {
            while (true) {
                val dequeued = lock.withLock {
                    if (!currentSources.anyReady()) {
                        drainQueueToRetryLocked()
                        null
                    } else {
                        queue.removeFirstOrNull()?.let { item ->
                            queuedKeys.remove(item.key)
                            inFlightKeys += item.key
                            Triple(item, epoch.get(), currentSources)
                        }
                    }
                } ?: return
                val (job, startedEpoch, sourcesSnapshot) = dequeued
                if (startedEpoch != lastEpoch) {
                    consecutiveErrors = 0
                    lastEpoch = startedEpoch
                }

                var finishedPath: String? = null
                var recordMiss = false
                var failedTransient = false
                var unavailable = false

                try {
                    when (val res = ArtistPictureLookup.fetchArtistPicture(job.name, sourcesSnapshot)) {
                        is ArtistPictureResult.Found -> {
                            val saved = savePictureBytes(job.key, res.bytes)
                            if (saved != null) {
                                finishedPath = saved
                            } else {
                                recordMiss = true
                            }
                        }
                        ArtistPictureResult.NotFound -> recordMiss = true
                        ArtistPictureResult.Unavailable -> unavailable = true
                        ArtistPictureResult.Transient -> failedTransient = true
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (_: Exception) {
                    failedTransient = true
                }

                val nowEpoch = epoch.get()
                val staleEpoch = nowEpoch != startedEpoch
                if (staleEpoch) {
                    // Sources widened mid-fetch: don't record a stale miss or abort the new epoch.
                    consecutiveErrors = 0
                    lastEpoch = nowEpoch
                    lock.withLock {
                        inFlightKeys.remove(job.key)
                        if (finishedPath == null && job.key !in queuedKeys && job.key !in _paths.value) {
                            queue.addLast(job)
                            queuedKeys += job.key
                        }
                    }
                    if (finishedPath != null) publishPaths(mapOf(job.key to finishedPath))
                    continue
                }

                consecutiveErrors = when {
                    finishedPath != null || recordMiss -> 0
                    unavailable -> MAX_ERRORS_IN_A_ROW
                    failedTransient -> consecutiveErrors + 1
                    else -> consecutiveErrors
                }

                lock.withLock {
                    inFlightKeys.remove(job.key)
                    if (failedTransient || unavailable) {
                        retryJobs[job.key] = job.name
                    }
                    if (consecutiveErrors >= MAX_ERRORS_IN_A_ROW) {
                        drainQueueToRetryLocked()
                    }
                }

                if (finishedPath != null) {
                    publishPaths(mapOf(job.key to finishedPath))
                } else if (recordMiss) {
                    runCatching { recordArtistPictureMiss(job.key) }
                }

                if (consecutiveErrors >= MAX_ERRORS_IN_A_ROW) return
            }
        } finally {
            lock.withLock { activeWorkers = (activeWorkers - 1).coerceAtLeast(0) }
        }
    }

    private fun drainQueueToRetryLocked() {
        while (queue.isNotEmpty()) {
            val item = queue.removeFirst()
            queuedKeys.remove(item.key)
            retryJobs[item.key] = item.name
        }
    }

    private suspend fun savePictureBytes(key: String, bytes: ByteArray): String? = withContext(Dispatchers.IO) {
        runCatching { saveArtistPicture(key, bytes) }.getOrNull()
    }

    private suspend fun publishPaths(additions: Map<String, String>) {
        if (additions.isEmpty()) return
        lock.withLock {
            val current = _paths.value
            val updated = HashMap<String, String>(current.size + additions.size)
            updated.putAll(current)
            updated.putAll(additions)
            _paths.value = updated
        }
    }

    private companion object {
        const val WORKERS = 2
        const val MAX_ERRORS_IN_A_ROW = 3
    }
}
