package dev.okarin.azurose.online.ytm

import org.json.JSONArray
import org.json.JSONObject
import uniffi.azurose_ffi.YtmTrackInfo

/** [YtmTrackInfo] lists as JSON, for session commands and saved UI state. */
object YtmTrackCodec {
    fun encode(tracks: List<YtmTrackInfo>): String = JSONArray().apply {
        tracks.forEach { t ->
            put(
                JSONObject()
                    .put("v", t.videoId)
                    .put("t", t.title)
                    .put("a", t.artist)
                    .put("al", t.album)
                    .put("d", t.durationSecs)
                    .putOpt("art", t.artworkUrl)
                    .putOpt("ab", t.artistBrowseId)
                    .putOpt("alb", t.albumBrowseId)
                    .putOpt("pl", t.playlistId),
            )
        }
    }.toString()

    fun decode(json: String?): List<YtmTrackInfo> {
        if (json.isNullOrEmpty()) return emptyList()
        val arr = runCatching { JSONArray(json) }.getOrNull() ?: return emptyList()
        return (0 until arr.length()).mapNotNull { i ->
            val o = arr.optJSONObject(i) ?: return@mapNotNull null
            YtmTrackInfo(
                videoId = o.optString("v"),
                title = o.optString("t"),
                artist = o.optString("a"),
                album = o.optString("al"),
                durationSecs = o.optDouble("d", 0.0),
                artworkUrl = o.optStringOrNull("art"),
                artistBrowseId = o.optStringOrNull("ab"),
                albumBrowseId = o.optStringOrNull("alb"),
                playlistId = o.optStringOrNull("pl"),
            )
        }
    }

    private fun JSONObject.optStringOrNull(key: String): String? =
        if (has(key) && !isNull(key)) optString(key).takeIf { it.isNotEmpty() } else null
}
