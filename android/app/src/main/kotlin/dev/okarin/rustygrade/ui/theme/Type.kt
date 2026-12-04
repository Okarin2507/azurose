package dev.okarin.rustygrade.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/**
 * Text roles of one theme. Lonetrail: monospace tracked caps for chrome (titles, chips, buttons,
 * labels), sans for user metadata. Material: the system sans everywhere, with Material 3 weights
 * and tracking; numbers keep tabular figures so counters don't jitter.
 */
class OrbitTypeSet(material: Boolean) {
    /** A chrome label: mono in Lonetrail, a Material label/title in sans. */
    private val hud = { size: Double, weight: FontWeight, tracking: Double, line: Double ->
        if (material) {
            TextStyle(
                fontFamily = Sans,
                fontSize = (size + 1.0).sp,
                fontWeight = if (weight == FontWeight.Normal) FontWeight.Normal else FontWeight.Medium,
                letterSpacing = (if (tracking > 0.0) 0.1 else 0.0).sp,
                lineHeight = (line + 2.0).sp,
            )
        } else {
            TextStyle(fontFamily = Mono, fontSize = size.sp, fontWeight = weight, letterSpacing = tracking.sp, lineHeight = line.sp)
        }
    }

    private fun mono(size: Double, weight: FontWeight, tracking: Double, line: Double = size + 4) = hud(size, weight, tracking, line)

    /** Figures: mono in Lonetrail, tabular sans in Material. */
    private fun num(size: Double, weight: FontWeight, tracking: Double, line: Double = size + 4) =
        if (materialSet) {
            TextStyle(
                fontFamily = Sans,
                fontSize = (size + 1.0).sp,
                fontWeight = if (weight == FontWeight.Normal) FontWeight.Normal else FontWeight.Medium,
                lineHeight = (line + 2.0).sp,
                fontFeatureSettings = "tnum",
            )
        } else {
            mono(size, weight, tracking, line)
        }

    private fun sans(size: Double, weight: FontWeight, line: Double = size + 6) =
        TextStyle(fontFamily = Sans, fontSize = size.sp, fontWeight = weight, lineHeight = line.sp)

    private fun pick(lonetrail: TextStyle, material: TextStyle) = if (materialSet) material else lonetrail
    private val materialSet = material

    val screenTitle = pick(mono(15.0, FontWeight.Bold, 2.0), sans(22.0, FontWeight.Normal, 28.0))
    val heroTitle = sans(22.0, FontWeight.Bold, 28.0)
    val section = pick(mono(11.0, FontWeight.Bold, 1.6), sans(14.0, FontWeight.Medium, 20.0).copy(letterSpacing = 0.1.sp))
    val kicker = pick(mono(10.0, FontWeight.Bold, 1.2), sans(14.0, FontWeight.Medium, 20.0).copy(letterSpacing = 0.1.sp))
    val button = pick(mono(12.0, FontWeight.Bold, 0.8, 16.0), sans(14.0, FontWeight.Medium, 20.0).copy(letterSpacing = 0.1.sp))
    val chip = pick(mono(11.0, FontWeight.Bold, 1.0), sans(14.0, FontWeight.Medium, 20.0).copy(letterSpacing = 0.1.sp))
    val navLabel = pick(mono(10.0, FontWeight.Medium, 0.8), sans(12.0, FontWeight.Medium, 16.0).copy(letterSpacing = 0.5.sp))
    val navLabelActive = pick(mono(10.0, FontWeight.Bold, 0.8), sans(12.0, FontWeight.Bold, 16.0).copy(letterSpacing = 0.5.sp))
    val badge = mono(10.0, FontWeight.SemiBold, 0.5)
    val heroMeta = mono(10.0, FontWeight.SemiBold, 0.8)
    val cardBadge = mono(10.0, FontWeight.SemiBold, 0.4)
    val numeric = num(12.0, FontWeight.Normal, 0.0)
    val hudLine = mono(12.0, FontWeight.Normal, 1.0, 18.0)
    val hudBold = mono(12.0, FontWeight.Bold, 1.0, 18.0)
    val numericBold = num(12.0, FontWeight.Bold, 0.0)
    val tabChip = mono(11.0, FontWeight.Medium, 0.9)
    val tabChipActive = mono(11.0, FontWeight.Bold, 0.9)
    val microBadge = mono(9.0, FontWeight.Bold, 0.8)
    val bitGlyph = TextStyle(fontFamily = Mono, fontSize = 8.5.sp, fontWeight = FontWeight.Bold, lineHeight = 9.sp)
    val status = mono(11.0, FontWeight.Normal, 0.0)
    val statusBold = mono(11.0, FontWeight.Bold, 0.0)
    val counter = num(11.0, FontWeight.Normal, 0.6)
    val countBold = num(12.0, FontWeight.Bold, 0.6)
    val viewTab = mono(12.0, FontWeight.Medium, 1.0)
    val viewTabActive = mono(12.0, FontWeight.Bold, 1.0)
    val dialogTitle = pick(mono(14.0, FontWeight.Bold, 1.6), sans(22.0, FontWeight.Normal, 28.0))
    val terminalTitle = pick(mono(13.0, FontWeight.Bold, 0.6), sans(16.0, FontWeight.Medium, 22.0))
    val rowTitle = sans(14.0, FontWeight.SemiBold, 19.0)
    val rowTitleActive = sans(14.0, FontWeight.Bold, 19.0)
    val rowTitleSoft = sans(14.0, FontWeight.Medium, 19.0)
    val rowMeta = sans(12.0, FontWeight.Normal, 16.0)
    val cardTitle = sans(13.0, FontWeight.SemiBold, 17.0)
    val sheetTitle = sans(15.0, FontWeight.SemiBold, 20.0)
    val cardMeta = sans(12.0, FontWeight.Normal, 16.0)
    val tileTitle = sans(12.0, FontWeight.SemiBold, 16.0)
    val artistName = sans(15.0, FontWeight.Medium, 20.0)
    val artistMeta = mono(11.0, FontWeight.Normal, 0.4)
    val body = sans(13.0, FontWeight.Normal, 18.0)
    val previewTitle = sans(13.0, FontWeight.Medium, 18.0)
    val previewMeta = sans(11.0, FontWeight.Normal, 15.0)
    val input = sans(14.0, FontWeight.Normal, 20.0)
    val code = TextStyle(fontFamily = Mono, fontSize = 12.sp, fontWeight = FontWeight.Normal, lineHeight = 18.sp)
    val fieldSearch = sans(15.0, FontWeight.Normal, 20.0)
    val playerTitle = sans(16.0, FontWeight.Bold, 21.0)
    val playerArtist = sans(15.0, FontWeight.Normal, 21.0)
    val lyricLine = sans(16.0, FontWeight.Normal, 24.0)
    val lyricActive = sans(20.0, FontWeight.Bold, 28.0)
    val lyricMid = sans(16.0, FontWeight.Medium, 24.0)

    companion object {
        val Lonetrail = OrbitTypeSet(material = false)
        val Material = OrbitTypeSet(material = true)
    }
}

/**
 * Named text roles. Color is left to the caller: the same role is drawn dim, bright or in the
 * accent depending on state. The style follows the active theme ([LocalTokens]).
 */
object OrbitType {
    private val set: OrbitTypeSet
        @Composable @ReadOnlyComposable get() =
            if (LocalTokens.current.isMaterial) OrbitTypeSet.Material else OrbitTypeSet.Lonetrail

    /** Screen title next to the accent bar: `LIBRARY`, `PLAYLISTS`. */
    val ScreenTitle: TextStyle @Composable @ReadOnlyComposable get() = set.screenTitle

    /** Big hero title on detail screens (album / playlist name stays sans: it is user metadata). */
    val HeroTitle: TextStyle @Composable @ReadOnlyComposable get() = set.heroTitle

    /** Section header, tracked: `DISC 1`, `SMART PLAYLISTS`. */
    val Section: TextStyle @Composable @ReadOnlyComposable get() = set.section

    /** The teal `— SYSTEM_NAV` kicker of the desktop sidebar. */
    val Kicker: TextStyle @Composable @ReadOnlyComposable get() = set.kicker
    val Button: TextStyle @Composable @ReadOnlyComposable get() = set.button
    val Chip: TextStyle @Composable @ReadOnlyComposable get() = set.chip
    val NavLabel: TextStyle @Composable @ReadOnlyComposable get() = set.navLabel
    val Badge: TextStyle @Composable @ReadOnlyComposable get() = set.badge

    /** The tracked `KIND // meta` line under a detail hero title. */
    val HeroMeta: TextStyle @Composable @ReadOnlyComposable get() = set.heroMeta

    /** `year · N TRACKS` under an album card. */
    val CardBadge: TextStyle @Composable @ReadOnlyComposable get() = set.cardBadge
    val Numeric: TextStyle @Composable @ReadOnlyComposable get() = set.numeric
    val Hud: TextStyle @Composable @ReadOnlyComposable get() = set.hudLine
    val HudBold: TextStyle @Composable @ReadOnlyComposable get() = set.hudBold
    val NumericBold: TextStyle @Composable @ReadOnlyComposable get() = set.numericBold
    val NavLabelActive: TextStyle @Composable @ReadOnlyComposable get() = set.navLabelActive

    /** The player's `ART` / `LYRICS` / `QUEUE` switcher. */
    val TabChip: TextStyle @Composable @ReadOnlyComposable get() = set.tabChip
    val TabChipActive: TextStyle @Composable @ReadOnlyComposable get() = set.tabChipActive
    val MicroBadge: TextStyle @Composable @ReadOnlyComposable get() = set.microBadge

    /** The two-line `10/01` bit-perfect glyph inside its square frame. */
    val BitGlyph: TextStyle @Composable @ReadOnlyComposable get() = set.bitGlyph

    /** Small status lines: scan progress, counts, banners. */
    val Status: TextStyle @Composable @ReadOnlyComposable get() = set.status
    val StatusBold: TextStyle @Composable @ReadOnlyComposable get() = set.statusBold
    val Counter: TextStyle @Composable @ReadOnlyComposable get() = set.counter
    val CountBold: TextStyle @Composable @ReadOnlyComposable get() = set.countBold

    /** The library's `ALBUMS` / `ARTISTS` view switch. */
    val ViewTab: TextStyle @Composable @ReadOnlyComposable get() = set.viewTab
    val ViewTabActive: TextStyle @Composable @ReadOnlyComposable get() = set.viewTabActive

    /** Dialog / sheet heading and the terminal-style panel title. */
    val DialogTitle: TextStyle @Composable @ReadOnlyComposable get() = set.dialogTitle
    val TerminalTitle: TextStyle @Composable @ReadOnlyComposable get() = set.terminalTitle

    val RowTitle: TextStyle @Composable @ReadOnlyComposable get() = set.rowTitle
    val RowTitleActive: TextStyle @Composable @ReadOnlyComposable get() = set.rowTitleActive

    /** Lighter row title for dense secondary lists (the queue). */
    val RowTitleSoft: TextStyle @Composable @ReadOnlyComposable get() = set.rowTitleSoft
    val RowMeta: TextStyle @Composable @ReadOnlyComposable get() = set.rowMeta
    val CardTitle: TextStyle @Composable @ReadOnlyComposable get() = set.cardTitle

    /** Title in a bottom-sheet header (album / playlist name next to its cover). */
    val SheetTitle: TextStyle @Composable @ReadOnlyComposable get() = set.sheetTitle
    val CardMeta: TextStyle @Composable @ReadOnlyComposable get() = set.cardMeta

    /** Title under a small picker tile (online cover candidates). */
    val TileTitle: TextStyle @Composable @ReadOnlyComposable get() = set.tileTitle

    /** Artist list row: the name and its `N ALBUMS · M TRACKS` line. */
    val ArtistName: TextStyle @Composable @ReadOnlyComposable get() = set.artistName
    val ArtistMeta: TextStyle @Composable @ReadOnlyComposable get() = set.artistMeta
    val Body: TextStyle @Composable @ReadOnlyComposable get() = set.body

    /** Compact two-line preview rows (smart playlist matches). */
    val PreviewTitle: TextStyle @Composable @ReadOnlyComposable get() = set.previewTitle
    val PreviewMeta: TextStyle @Composable @ReadOnlyComposable get() = set.previewMeta
    val Input: TextStyle @Composable @ReadOnlyComposable get() = set.input

    /** Mono body for multi-line editors (synced lyrics). */
    val Code: TextStyle @Composable @ReadOnlyComposable get() = set.code

    /** Text inside a `BasicTextField`, which takes its color from the style. */
    val FieldText: TextStyle @Composable @ReadOnlyComposable get() = set.input.copy(color = Orbit.Text)
    val FieldCode: TextStyle @Composable @ReadOnlyComposable get() = set.code.copy(color = Orbit.Text)

    /** Typed search text: sans, a step above [Body] for legibility. */
    val FieldSearch: TextStyle @Composable @ReadOnlyComposable get() = set.fieldSearch.copy(color = Orbit.Text)

    /** Title / artist under the full-player artwork. */
    val PlayerTitle: TextStyle @Composable @ReadOnlyComposable get() = set.playerTitle
    val PlayerArtist: TextStyle @Composable @ReadOnlyComposable get() = set.playerArtist

    /** Lyrics: an unsynced line, the active synced line, and its neighbours. */
    val LyricLine: TextStyle @Composable @ReadOnlyComposable get() = set.lyricLine
    val LyricActive: TextStyle @Composable @ReadOnlyComposable get() = set.lyricActive
    val LyricMid: TextStyle @Composable @ReadOnlyComposable get() = set.lyricMid
}
