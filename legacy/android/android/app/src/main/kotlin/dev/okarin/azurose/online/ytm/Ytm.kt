package dev.okarin.azurose.online.ytm

import android.content.Context

/**
 * Process-wide YouTube Music services. [init] only stores the context; every piece is built on
 * first use, so a user who never turns YouTube Music on pays nothing.
 */
object Ytm {
    @Volatile
    private var appContext: Context? = null

    fun init(context: Context) {
        appContext = context.applicationContext
    }

    /** Stream quality setting key (`low` / `normal` / `high`), set from the playback settings. */
    @Volatile
    var quality: String = "high"

    private val context: Context get() = checkNotNull(appContext) { "Ytm.init was not called" }

    val auth: YtmAuthStore by lazy { YtmAuthStore(context) }
    val client: InnertubeClient by lazy { InnertubeClient(auth) }
    val decipher: YtmDecipher by lazy { YtmDecipher(context, client) }
    val resolver: YtmStreamResolver by lazy { YtmStreamResolver(auth, client, decipher) }
    val repository: YtmRepository by lazy { YtmRepository(auth, client) }

    /** Signs out: drops the stored cookies, cached stream URLs and the solver sandbox. */
    fun signOut() {
        auth.signOut()
        resolver.clear()
        decipher.release()
    }
}
