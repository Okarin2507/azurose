package dev.okarin.azurose.online.ytm

import android.content.Context
import android.os.SystemClock
import androidx.annotation.WorkerThread
import androidx.javascriptengine.JavaScriptIsolate
import androidx.javascriptengine.JavaScriptSandbox
import java.util.concurrent.CancellationException
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.concurrent.atomic.AtomicInteger
import uniffi.azurose_ffi.YtmCipherInfo
import uniffi.azurose_ffi.ytmPlayerJsUrl
import uniffi.azurose_ffi.ytmSignatureTimestamp
import uniffi.azurose_ffi.ytmSolverApply
import uniffi.azurose_ffi.ytmSolverBootstrap
import uniffi.azurose_ffi.ytmSolverCacheMiss
import uniffi.azurose_ffi.ytmSolverInstallProgram
import uniffi.azurose_ffi.ytmSolverPlayerId
import uniffi.azurose_ffi.ytmSolverProgram

/**
 * Solves signature-ciphered stream URLs (signed-in WEB_REMIX streams) with YouTube's own
 * `base.js` and the yt-dlp `ejs` solver, run in WebView's V8 through androidx JavaScriptSandbox
 * (an isolated process, no network or file access). The Rust core builds the JS programs.
 *
 * The sandbox costs tens of MB in its own process, so it starts on first use and closes after
 * [IDLE_CLOSE_MS] without work.
 */
class YtmDecipher(context: Context, private val client: InnertubeClient) {
    private val appContext = context.applicationContext

    /** Guards the fields below; never held across a network fetch of the watch page or `base.js`. */
    private val lock = Any()
    private val idle = Executors.newSingleThreadScheduledExecutor { r ->
        Thread(r, "ytm-decipher-idle").apply { isDaemon = true }
    }

    /** Bumped by [release]; work that started in an older generation discards its result. */
    private val generation = AtomicInteger()

    private class PlayerJs(val url: String, val id: String, val sts: Long, val fetchedAt: Long, val gen: Int)

    /** A fetched `base.js` kept only until [install] uses it, so it is downloaded once per player. */
    private class Script(val url: String, val text: String)

    private var player: PlayerJs? = null
    private var pendingScript: Script? = null
    private var sandbox: JavaScriptSandbox? = null
    private var isolate: JavaScriptIsolate? = null
    private var sandboxGen = 0
    private var installedId: String? = null
    private var idleClose: ScheduledFuture<*>? = null

    /**
     * Whether this device can run the solver: needs a WebView with JavaScriptSandbox and large
     * evaluations (`base.js` is ~2.5 MB). Without it, only anonymous streams play.
     */
    val supported: Boolean by lazy {
        runCatching { JavaScriptSandbox.isSupported() }.getOrDefault(false)
    }

    /** `signatureTimestamp` of the current `base.js`, fetching it when stale. */
    @WorkerThread
    fun signatureTimestamp(videoId: String): Long = resolvePlayer(videoId, generation.get()).sts

    /** The playable URL for [cipher], solved against the current `base.js`. */
    @WorkerThread
    fun solve(videoId: String, cipher: YtmCipherInfo): String {
        check(supported) { "Signature solving is not available on this device" }
        val g = generation.get()
        // Network first, outside the lock, so other resolves are not serialized behind it.
        val p = resolvePlayer(videoId, g)
        val needInstall = synchronized(lock) {
            isolate == null || sandboxGen != g || installedId != p.id
        }
        if (needInstall && synchronized(lock) { pendingScript?.url != p.url }) {
            val text = client.playerJs(p.url)
            synchronized(lock) {
                checkGeneration(g)
                pendingScript = Script(p.url, text)
            }
        }
        return synchronized(lock) {
            checkGeneration(g)
            cancelIdleClose()
            try {
                // Opened before the last release(): never reuse it.
                if (isolate != null && sandboxGen != g) closeSandbox()
                val iso = ensureIsolate(g)
                if (installedId != p.id) install(iso, p)
                val program = ytmSolverProgram(p.id, cipher)
                var out = eval(iso, program, SOLVE_TIMEOUT_MS)
                if (out == ytmSolverCacheMiss()) {
                    install(iso, p)
                    out = eval(iso, program, SOLVE_TIMEOUT_MS)
                }
                ytmSolverApply(cipher, out)
            } catch (e: Exception) {
                // A dead or wedged isolate: start clean next time.
                closeSandbox()
                throw e
            } finally {
                pendingScript = null
                scheduleIdleClose()
            }
        }
    }

    private fun checkGeneration(g: Int) {
        if (generation.get() != g) throw CancellationException("Signature solver was released")
    }

    /** The current player, fetching the watch page and `base.js` outside [lock] when stale. */
    private fun resolvePlayer(videoId: String, g: Int): PlayerJs {
        val cached = synchronized(lock) { player }
        if (cached != null && cached.gen == g && SystemClock.elapsedRealtime() - cached.fetchedAt < PLAYER_TTL_MS) {
            return cached
        }
        val url = ytmPlayerJsUrl(client.watchPage(videoId)) ?: error("No player script in the watch page")
        if (cached != null && cached.gen == g && cached.url == url) {
            val renewed = PlayerJs(cached.url, cached.id, cached.sts, SystemClock.elapsedRealtime(), g)
            return synchronized(lock) {
                checkGeneration(g)
                player = renewed
                renewed
            }
        }
        val js = client.playerJs(url)
        val sts = ytmSignatureTimestamp(js)?.toLong() ?: error("No signature timestamp in the player script")
        val fresh = PlayerJs(url, ytmSolverPlayerId(js), sts, SystemClock.elapsedRealtime(), g)
        return synchronized(lock) {
            checkGeneration(g)
            player = fresh
            // Kept for install(); the idle close drops it if no solve follows.
            pendingScript = Script(url, js)
            cancelIdleClose()
            scheduleIdleClose()
            fresh
        }
    }

    /** Loads `base.js`'s n/sig functions into the isolate, using the already fetched script when there is one. */
    private fun install(iso: JavaScriptIsolate, p: PlayerJs) {
        val js = pendingScript?.takeIf { it.url == p.url }?.text ?: client.playerJs(p.url)
        pendingScript = null
        val id = ytmSolverPlayerId(js)
        val result = eval(iso, ytmSolverInstallProgram(js, id), INSTALL_TIMEOUT_MS)
        check(result.trim('"') == "ok") { "Signature solver failed to load the player" }
        installedId = id
        if (id != p.id) {
            player = PlayerJs(p.url, id, ytmSignatureTimestamp(js)?.toLong() ?: p.sts, p.fetchedAt, p.gen)
        }
    }

    private fun ensureIsolate(g: Int): JavaScriptIsolate {
        isolate?.let { return it }
        val sb = sandbox ?: connectSandbox().also {
            sandbox = it
            sandboxGen = g
        }
        check(sb.isFeatureSupported(JavaScriptSandbox.JS_FEATURE_EVALUATE_WITHOUT_TRANSACTION_LIMIT)) {
            "This WebView cannot run the signature solver (update Android System WebView)"
        }
        val iso = sb.createIsolate()
        isolate = iso
        installedId = null
        eval(iso, ytmSolverBootstrap() + "\n;\"ok\"", INSTALL_TIMEOUT_MS)
        return iso
    }

    private fun connectSandbox(): JavaScriptSandbox {
        val future = JavaScriptSandbox.createConnectedInstanceAsync(appContext)
        try {
            return future.get(CONNECT_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        } catch (e: TimeoutException) {
            // It may still connect later; close it then instead of leaking the process.
            future.addListener({ runCatching { future.get().close() } }, idle)
            future.cancel(false)
            throw e
        }
    }

    private fun eval(iso: JavaScriptIsolate, code: String, timeoutMs: Long): String =
        iso.evaluateJavaScriptAsync(code).get(timeoutMs, TimeUnit.MILLISECONDS)

    private fun scheduleIdleClose() {
        idleClose = idle.schedule({ synchronized(lock) { closeSandbox() } }, IDLE_CLOSE_MS, TimeUnit.MILLISECONDS)
    }

    private fun cancelIdleClose() {
        idleClose?.cancel(false)
        idleClose = null
    }

    private fun closeSandbox() {
        runCatching { isolate?.close() }
        runCatching { sandbox?.close() }
        isolate = null
        sandbox = null
        installedId = null
        pendingScript = null
    }

    /**
     * Frees the sandbox soon (sign-out, feature turned off, low memory). Never blocks: it may be
     * called on the main thread while a solve holds [lock] over slow I/O, so the teardown runs on
     * the idle thread and in-flight work from before this call is discarded by the generation bump.
     */
    fun release() {
        val released = generation.incrementAndGet()
        idle.execute {
            synchronized(lock) {
                cancelIdleClose()
                // Anything created after this release() belongs to a newer generation: keep it.
                if (sandboxGen < released) closeSandbox()
                if ((player?.gen ?: released) < released) {
                    player = null
                    pendingScript = null
                }
            }
        }
    }

    private companion object {
        const val PLAYER_TTL_MS = 60L * 60 * 1000
        const val IDLE_CLOSE_MS = 3L * 60 * 1000
        const val CONNECT_TIMEOUT_MS = 15_000L
        const val INSTALL_TIMEOUT_MS = 45_000L
        const val SOLVE_TIMEOUT_MS = 10_000L
    }
}
