package dev.okarin.azurose.online.ytm

import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

/**
 * Innertube client identities, from yt-dlp's `INNERTUBE_CLIENTS` (via Kopuz `clients.rs` and the
 * desktop build). When playback breaks, compare these with yt-dlp's table first.
 */
data class YtmClientId(
    val name: String,
    val version: String,
    /** Sent as `X-YouTube-Client-Name`. */
    val id: String,
    val userAgent: String,
    val extraContext: Map<String, Any> = emptyMap(),
)

object YtmClients {
    /**
     * The anonymous client: plain stream URLs, no JS player, no proof-of-origin token
     * (it replaced ANDROID_VR, retired by YouTube on 2026-08-17).
     */
    val VISIONOS = YtmClientId(
        name = "VISIONOS",
        version = "1.02",
        id = "101",
        userAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
        extraContext = mapOf(
            "deviceMake" to "Apple",
            "deviceModel" to "RealityDevice17,1",
            "userAgent" to "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
            "osName" to "visionOS",
            "osVersion" to "26.5.23O471",
        ),
    )

    /** The YouTube Music Android app: used only for the timed-lyrics tab. */
    val ANDROID_MUSIC = YtmClientId(
        name = "ANDROID_MUSIC",
        version = "7.27.52",
        id = "21",
        userAgent = "com.google.android.apps.youtube.music/7.27.52 (Linux; U; Android 11) gzip",
        extraContext = mapOf("androidSdkVersion" to 30),
    )

    /** Signed-in web client: browse, search, library and (with deciphering) Premium streams. */
    fun webRemix(): YtmClientId = YtmClientId(
        name = "WEB_REMIX",
        version = webRemixVersion(),
        id = "67",
        userAgent = YtmHttp.WEB_USER_AGENT,
    )

    /** Fallback when the dated version is refused (HTTP 400). */
    const val WEB_REMIX_FALLBACK_VERSION = "1.20250101.01.00"

    /**
     * `1.YYYYMMDD.01.00` for today (UTC), like the desktop build: YouTube serves stale web clients
     * degraded answers long before it refuses them.
     */
    fun webRemixVersion(): String =
        "1." + LocalDate.now(ZoneOffset.UTC).format(DateTimeFormatter.BASIC_ISO_DATE) + ".01.00"
}
