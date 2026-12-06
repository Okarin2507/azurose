package dev.okarin.rustygrade.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable

/**
 * UI wording per theme (the desktop `theme::label`). The source strings are Lonetrail's HUD labels
 * (`LIBRARY_SOURCES`); Material shows them in sentence case.
 */
object Labels {
    /** Words that keep their spelling in a sentence-case label. */
    private val FIXED = listOf(
        "AAC", "AIFF", "ALAC", "APE", "API", "APIs", "APO", "AutoEQ", "BPM", "CAA", "CD", "DAC", "dB", "DoP", "DSD",
        "EBU", "EQ", "FLAC", "HP", "HS", "HW", "Hz", "ID", "iTunes", "JSON", "kbps", "kHz", "KuGou", "LP", "LRC",
        "LRCLIB", "LS", "LUFS", "M3U", "M3U8", "MP3", "MusicBrainz", "NetEase", "OEM", "OGG", "OK",
        "OPUS", "OST", "OVH", "PCM", "PEQ", "PK", "Q", "R128", "ReplayGain", "RG", "SAF", "UAC", "UAC1",
        "UAC2", "URL", "USB", "WAV", "WMA", "ZIP", "Deezer", "Discogs", "TheAudioDB", "fanart",
        "tv", "Rustygrade", "Lonetrail", "Material", "Android", "Auto", "MediaStore", "24BIT",
        "16BIT", "32BIT", "Spotify", "YouTube", "YT",
    )

    /** `"GRAPHICS_&_DISPLAY"` → `"Graphics & display"`; `"SCAN_COMPLETE // 3 NEW"` → `"Scan complete · 3 new"`. */
    fun sentence(s: String, continues: Boolean = false): String {
        val src = s.replace('_', ' ').replace(" // ", " · ")
        val out = StringBuilder(src.length)
        val word = StringBuilder()
        var wordStart = 0
        var start = !continues
        fun flush(wordEnd: Int) {
            if (word.isEmpty()) return
            val w = word.toString()
            val fixed = FIXED.firstOrNull { it.equals(w, ignoreCase = true) }
            val rangeLetter = w.length == 1 && w[0].isLetter() &&
                ((wordStart > 0 && src[wordStart - 1] == '-') || (wordEnd < src.length && src[wordEnd] == '-'))
            when {
                fixed != null -> out.append(fixed)
                rangeLetter -> out.append(w[0].uppercaseChar())
                start -> out.append(w.first().uppercaseChar()).append(w.substring(1).lowercase())
                else -> out.append(w.lowercase())
            }
            start = false
            word.setLength(0)
        }
        for (i in src.indices) {
            val ch = src[i]
            if (ch.isLetterOrDigit()) {
                if (word.isEmpty()) wordStart = i
                word.append(ch)
                continue
            }
            flush(i)
            if (ch in ".!?·/(") start = ch in ".!?"
            out.append(ch)
        }
        flush(src.length)
        return out.toString()
    }

    /** Has letters and none of them lowercase: one of our HUD labels, not prose or metadata. */
    fun isHud(s: String): Boolean = s.any(Char::isLetter) && s.none(Char::isLowerCase)

    /** [hud] for a known theme. */
    fun hud(s: String, material: Boolean): String {
        if (!material) return s
        if (isHud(s)) return sentence(s)
        // `PLAYBACK_FAILED // file not found`: only the label part is ours to reword.
        val split = s.indexOf(" // ")
        if (split >= 0 && isHud(s.substring(0, split))) {
            return sentence(s.substring(0, split)) + " · " + s.substring(split + 4)
        }
        // Composed status lines: parts that are already worded stay, the rest is ours.
        if (" · " in s) {
            return s.split(" · ").joinToString(" · ") { if (isHud(it)) sentence(it) else it }
        }
        return s
    }

    /** [hud] for a part that continues a line (`USB: … · waiting for playback`): no leading capital. */
    fun hudNext(s: String, material: Boolean): String =
        if (material && isHud(s)) sentence(s, continues = true) else s
}

/**
 * An all-caps HUD label as the active theme words it. Text with any lowercase letter is returned
 * unchanged, so it is safe on mixed content; never pass user metadata (an all-caps title would be
 * reworded).
 */
@Composable
@ReadOnlyComposable
fun hud(s: String): String = Labels.hud(s, LocalTokens.current.isMaterial)

/** Headings Lonetrail shows in capitals; Material keeps them as written. */
@Composable
@ReadOnlyComposable
fun caps(s: String): String = if (LocalTokens.current.isMaterial) s else s.uppercase()

/**
 * A banner's text, worded when it is drawn so a visible banner follows a live theme switch
 * without mutating user metadata or exception messages.
 */
class Notice(private val build: (material: Boolean) -> String) {
    val text: String
        @Composable
        @ReadOnlyComposable
        get() = build(LocalTokens.current.isMaterial)

    fun format(material: Boolean): String = build(material)

    companion object {
        fun hud(label: String): Notice = Notice { m -> Labels.hud(label, m) }

        fun failure(e: Exception, fallback: String): Notice = Notice { m ->
            e.message?.let { if (m) it else it.uppercase() } ?: Labels.hud(fallback, m)
        }
    }
}
