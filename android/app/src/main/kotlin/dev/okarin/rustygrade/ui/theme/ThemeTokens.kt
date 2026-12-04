package dev.okarin.rustygrade.ui.theme

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import uniffi.rustygrade_ffi.MaterialSchemeInfo

/** Which component shapes and ornaments are drawn (the desktop `theme::Decor`). */
enum class Decor {
    /** HUD labels, hard edges, hexagonal play button, corner ticks and spectrum rules. */
    Lonetrail,

    /** Material 3 components: rounded shapes, sentence-case labels, no ornaments. */
    Material,
}

/** Corner shapes by component (the desktop `Radii`). Lonetrail keeps hard edges everywhere. */
@Immutable
data class Radii(
    /** Icon buttons and toggles. */
    val icon: Shape,
    /** Text fields and drop-downs. */
    val field: Shape,
    /** Push buttons and segmented chips. */
    val control: Shape,
    /** Small tags, badges and tooltips. */
    val tag: Shape,
    /** List rows and menu entries (pressed and selected fills). */
    val row: Shape,
    /** Cover art. */
    val cover: Shape,
    /** Cards, tiles and sections. */
    val card: Shape,
    /** Menus and flyouts. */
    val menu: Shape,
    /** Bottom sheets: only the top corners. */
    val sheet: Shape,
    /** Modal dialogs. */
    val dialog: Shape,
    /** Artist pictures. */
    val artist: Shape,
) {
    companion object {
        val Lonetrail = Radii(
            icon = RoundedCornerShape(2.dp),
            field = RectangleShape,
            control = RectangleShape,
            tag = RectangleShape,
            row = RectangleShape,
            cover = RectangleShape,
            card = RectangleShape,
            menu = RectangleShape,
            sheet = RectangleShape,
            dialog = RectangleShape,
            artist = RectangleShape,
        )

        val Material = Radii(
            icon = CircleShape,
            field = RoundedCornerShape(8.dp),
            control = CircleShape,
            tag = RoundedCornerShape(8.dp),
            row = RoundedCornerShape(8.dp),
            cover = RoundedCornerShape(8.dp),
            card = RoundedCornerShape(12.dp),
            menu = RoundedCornerShape(12.dp),
            sheet = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
            dialog = RoundedCornerShape(28.dp),
            artist = CircleShape,
        )
    }
}

/**
 * Every color the UI draws with, by role (the desktop `theme::Tokens`). Screens read them through
 * [Orbit], whose names are the Lonetrail palette constants these replaced.
 */
@Immutable
data class ThemeTokens(
    // Surfaces, darkest first (in Lonetrail).
    /** Window background (VOID). */
    val background: Color,
    /** Deep panels: navigation bar, mini-bar, sheets (PANEL_DEEP). */
    val surfaceDeep: Color,
    /** Panels and rows on a panel (PANEL). */
    val surface: Color,
    /** Cards and covers at rest (CARD). */
    val card: Color,
    /** Raised cards, menus, dialogs (RAISED). */
    val raised: Color,
    /** Pressed surfaces (HOVER). */
    val hover: Color,

    // Lines.
    val line: Color,
    val lineSoft: Color,
    val lineStrong: Color,

    // Text, brightest first.
    val text: Color,
    val textSoft: Color,
    val textDim: Color,
    val textMute: Color,

    // Main action (filled button). Lonetrail: an off-white block with dark text.
    val primary: Color,
    val onPrimary: Color,

    // Selected chips, toggled buttons and current navigation entries.
    val activeContainer: Color,
    val onActiveContainer: Color,
    /** Outline of a selected chip; transparent in Material, which separates by tone. */
    val activeBorder: Color,

    /** Text field background. */
    val field: Color,

    // Roles.
    /** Selection, focus and "on" outlines (GOLD). */
    val active: Color,
    /** Healthy status, toggles, meters (TEAL). */
    val positive: Color,
    /** The terminal "online" LED (GREEN). */
    val online: Color,
    /** Warm brand highlight (ORANGE). */
    val warm: Color,
    /** Attention without an error (GOLD). */
    val caution: Color,
    /** Destructive actions and errors (DANGER). */
    val danger: Color,
    /** Text and glyphs on a saturated role fill ([active], [positive], [danger]). */
    val onFill: Color,

    /** Modal scrims and dimming layers. */
    val scrim: Color,

    /**
     * The accent the UI highlights with: the cover accent in Lonetrail, Material's primary. `null`
     * keeps the cover accent ([LocalAccent]) as it is.
     */
    val accent: Color?,

    val radius: Radii,
    val decor: Decor,
    /** Whether surfaces are dark (status bar icons, Material components). */
    val dark: Boolean,
) {
    val isMaterial: Boolean get() = decor == Decor.Material

    /** [lonetrail] or [material], by the active decoration. */
    fun <T> pick(lonetrail: T, material: T): T = if (isMaterial) material else lonetrail

    companion object {
        /** The Orbit Terminal "Lonetrail" look: the exact values of the former constants. */
        val Lonetrail = ThemeTokens(
            background = OrbitPalette.Void,
            surfaceDeep = OrbitPalette.PanelDeep,
            surface = OrbitPalette.Panel,
            card = OrbitPalette.Card,
            raised = OrbitPalette.Raised,
            hover = OrbitPalette.Hover,
            line = OrbitPalette.Line,
            lineSoft = OrbitPalette.LineSoft,
            lineStrong = OrbitPalette.BorderStrong,
            text = OrbitPalette.Text,
            textSoft = OrbitPalette.TextSoft,
            textDim = OrbitPalette.TextDim,
            textMute = OrbitPalette.TextMute,
            primary = OrbitPalette.Text,
            onPrimary = OrbitPalette.Void,
            activeContainer = OrbitPalette.Gold.copy(alpha = Alpha.Tint),
            onActiveContainer = OrbitPalette.Gold,
            activeBorder = OrbitPalette.Gold,
            field = OrbitPalette.Void,
            active = OrbitPalette.Gold,
            positive = OrbitPalette.Teal,
            online = OrbitPalette.Green,
            warm = OrbitPalette.Orange,
            caution = OrbitPalette.Gold,
            danger = OrbitPalette.Danger,
            onFill = OrbitPalette.Void,
            scrim = Color.Black,
            accent = null,
            radius = Radii.Lonetrail,
            decor = Decor.Lonetrail,
            dark = true,
        )

        /** Material 3 roles of a generated scheme (`material_scheme_of`). */
        fun material(s: MaterialSchemeInfo): ThemeTokens {
            fun c(rgb: UInt) = colorOfRgb(rgb.toLong())
            val surface = c(s.surface)
            val variant = c(s.onSurfaceVariant)
            val primary = c(s.primary)
            val onPrimary = c(s.onPrimary)
            // Opaque blends, so muted text stays the same over any surface it is drawn on.
            val muted = { t: Float -> lerp(variant, surface, t) }
            return ThemeTokens(
                background = surface,
                surfaceDeep = c(s.surfaceContainerLow),
                surface = c(s.surfaceContainer),
                card = c(s.surfaceContainerLow),
                raised = c(s.surfaceContainerHigh),
                hover = c(s.surfaceContainerHighest),
                line = c(s.outlineVariant),
                lineSoft = lerp(c(s.outlineVariant), surface, 0.45f),
                lineStrong = c(s.outline),
                text = c(s.onSurface),
                textSoft = c(s.onSurface),
                textDim = variant,
                textMute = muted(0.16f),
                primary = primary,
                onPrimary = onPrimary,
                activeContainer = c(s.secondaryContainer),
                onActiveContainer = c(s.onSecondaryContainer),
                activeBorder = Color.Transparent,
                field = c(s.surfaceContainerHighest),
                active = primary,
                positive = primary,
                online = primary,
                warm = c(s.tertiary),
                caution = c(s.tertiary),
                danger = c(s.error),
                onFill = onPrimary,
                scrim = Color.Black,
                accent = primary,
                radius = Radii.Material,
                decor = Decor.Material,
                dark = s.dark,
            )
        }

        /** Colors between [a] and [b]; shapes and decoration are already [b]'s. */
        fun lerp(a: ThemeTokens, b: ThemeTokens, t: Float): ThemeTokens {
            if (t >= 1f) return b
            fun l(x: Color, y: Color) = lerp(x, y, t)
            return ThemeTokens(
                background = l(a.background, b.background),
                surfaceDeep = l(a.surfaceDeep, b.surfaceDeep),
                surface = l(a.surface, b.surface),
                card = l(a.card, b.card),
                raised = l(a.raised, b.raised),
                hover = l(a.hover, b.hover),
                line = l(a.line, b.line),
                lineSoft = l(a.lineSoft, b.lineSoft),
                lineStrong = l(a.lineStrong, b.lineStrong),
                text = l(a.text, b.text),
                textSoft = l(a.textSoft, b.textSoft),
                textDim = l(a.textDim, b.textDim),
                textMute = l(a.textMute, b.textMute),
                primary = l(a.primary, b.primary),
                onPrimary = l(a.onPrimary, b.onPrimary),
                activeContainer = l(a.activeContainer, b.activeContainer),
                onActiveContainer = l(a.onActiveContainer, b.onActiveContainer),
                activeBorder = l(a.activeBorder, b.activeBorder),
                field = l(a.field, b.field),
                active = l(a.active, b.active),
                positive = l(a.positive, b.positive),
                online = l(a.online, b.online),
                warm = l(a.warm, b.warm),
                caution = l(a.caution, b.caution),
                danger = l(a.danger, b.danger),
                onFill = l(a.onFill, b.onFill),
                scrim = l(a.scrim, b.scrim),
                accent = if (a.accent != null && b.accent != null) l(a.accent, b.accent) else b.accent,
                radius = b.radius,
                decor = b.decor,
                dark = b.dark,
            )
        }
    }
}

/**
 * The tokens of the app chrome ([tokens]) and of content drawn over artwork ([media]: the
 * full-screen player, detail heroes), which stays light-on-dark in every theme because the
 * backdrop is the cover, not a theme surface.
 */
@Immutable
data class ResolvedTheme(val tokens: ThemeTokens, val media: ThemeTokens) {
    companion object {
        val Lonetrail = ResolvedTheme(ThemeTokens.Lonetrail, ThemeTokens.Lonetrail)

        fun lerp(a: ResolvedTheme, b: ResolvedTheme, t: Float): ResolvedTheme =
            ResolvedTheme(ThemeTokens.lerp(a.tokens, b.tokens, t), ThemeTokens.lerp(a.media, b.media, t))
    }
}

/** The token set the UI is drawn with. */
val LocalTokens = compositionLocalOf { ThemeTokens.Lonetrail }

/** The token set for content over artwork (see [ResolvedTheme.media]). */
val LocalMediaTokens = compositionLocalOf { ThemeTokens.Lonetrail }

/** Material's pill radius in dp, for hand-drawn shapes. */
val PillRadius: Dp = 999.dp
