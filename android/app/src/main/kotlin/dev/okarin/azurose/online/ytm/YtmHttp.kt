package dev.okarin.azurose.online.ytm

import java.util.concurrent.TimeUnit
import okhttp3.ConnectionPool
import okhttp3.Interceptor
import okhttp3.OkHttpClient
import okhttp3.Response

/**
 * One OkHttp client for YouTube Music: Innertube calls, artwork (Coil) and the audio/video streams
 * (ExoPlayer), so they share connection pools and HTTP/2 sessions.
 */
object YtmHttp {
    /** Desktop browser UA for `music.youtube.com` (WEB_REMIX); matches Kopuz / yt-dlp. */
    const val WEB_USER_AGENT =
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0"

    const val MUSIC_ORIGIN = "https://music.youtube.com"

    /** Innertube JSON answers are a few MB at most; anything bigger is refused. */
    const val MAX_JSON_BYTES = 12L * 1024 * 1024

    /** Headers that carry the sign-in; they must never reach a host other than the one first called. */
    private val CREDENTIAL_HEADERS = listOf("Cookie", "Authorization", "X-Goog-AuthUser", "X-Origin")

    /**
     * A network interceptor sees every redirect hop. OkHttp itself drops only `Authorization` on a
     * cross-host redirect, but the sign-in is a hand-set `Cookie` (plus `X-Goog-AuthUser` / `X-Origin`),
     * so strip all of them whenever the hop's host differs from the host the call started on.
     */
    private fun stripCredentialsOnCrossHostRedirect(chain: Interceptor.Chain): Response {
        val req = chain.request()
        if (req.url.host == chain.call().request().url.host) return chain.proceed(req)
        val b = req.newBuilder()
        CREDENTIAL_HEADERS.forEach { b.removeHeader(it) }
        return chain.proceed(b.build())
    }

    val client: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(20, TimeUnit.SECONDS)
            .callTimeout(60, TimeUnit.SECONDS)
            // CDN sockets idle out well inside a minute: don't keep dead ones around.
            .connectionPool(ConnectionPool(4, 20, TimeUnit.SECONDS))
            .addNetworkInterceptor(::stripCredentialsOnCrossHostRedirect)
            .followRedirects(true)
            .followSslRedirects(false)
            .retryOnConnectionFailure(true)
            .build()
    }

    /** Stream client: no call timeout (a track downloads for minutes), read timeout per chunk. */
    val streamClient: OkHttpClient by lazy {
        client.newBuilder()
            .callTimeout(0, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .build()
    }
}
