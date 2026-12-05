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
        "AAC", "AIFF", "ALAC", "APE", "API", "APIs", "BPM", "CAA", "CD", "DAC", "dB", "DSD", "EBU",
        "EQ", "FLAC", "HW", "Hz", "ID", "iTunes", "JSON", "kbps", "kHz", "KuGou", "LRC", "LRCLIB",
        "LUFS", "M3U", "M3U8", "MP3", "MusicBrainz", "NetEase", "OGG", "OST", "PCM", "Q", "R128",
        "ReplayGain", "RG", "SAF", "USB", "UAC1", "UAC2", "URL", "WAV", "WMA", "ZIP", "Deezer",
        "Discogs", "TheAudioDB", "fanart", "tv", "Rustygrade", "Lonetrail", "Material", "Android",
        "Auto", "MediaStore", "Lyrics.ovh", "ovh", "AAC-LC", "OPUS", "Opus", "24BIT", "16BIT", "32BIT",
    )

    /** `"GRAPHICS_&_DISPLAY"` → `"Graphics & display"`; `"SCAN_COMPLETE // 3 NEW"` → `"Scan complete · 3 new"`. */
    fun sentence(s: String, continues: Boolean = false): String {
        val src = s.replace('_', ' ').replace(" // ", " · ")
        val out = StringBuilder(src.length)
        val word = StringBuilder()
        var start = !continues
        fun flush() {
            if (word.isEmpty()) return
            val w = word.toString()
            val fixed = FIXED.firstOrNull { it.equals(w, ignoreCase = true) }
            when {
                fixed != null -> out.append(fixed)
                start -> out.append(w.first().uppercaseChar()).append(w.substring(1).lowercase())
                else -> out.append(w.lowercase())
            }
            start = false
            word.setLength(0)
        }
        for (ch in src) {
            if (ch.isLetterOrDigit()) {
                word.append(ch)
                continue
            }
            flush()
            if (ch in ".!?·/(") start = ch in ".!?"
            out.append(ch)
        }
        flush()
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
