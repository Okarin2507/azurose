package dev.okarin.rustygrade.ui.theme

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.dp
import uniffi.rustygrade_ffi.MaterialSchemeInfo

/** Material 3 corner shapes by component role. */
object AppRadii {
    /** Icon buttons and toggles. */
    val icon: Shape = CircleShape
    /** Text fields and drop-downs. */
    val field: Shape = RoundedCornerShape(8.dp)
    /** Push buttons and segmented chips. */
    val control: Shape = CircleShape
    /** Small tags, badges and tooltips. */
    val tag: Shape = RoundedCornerShape(8.dp)
    /** List rows and menu entries (pressed and selected fills). */
    val row: Shape = RoundedCornerShape(8.dp)
    /** Cover art. */
    val cover: Shape = RoundedCornerShape(8.dp)
    /** Cards, tiles and sections. */
    val card: Shape = RoundedCornerShape(12.dp)
    /** Menus and flyouts. */
    val menu: Shape = RoundedCornerShape(12.dp)
    /** Bottom sheets: only the top corners. */
    val sheet: Shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
    /** Modal dialogs. */
    val dialog: Shape = RoundedCornerShape(28.dp)
    /** Artist pictures. */
    val artist: Shape = CircleShape
}

/**
 * Material 3 color tokens generated from the playing cover (or default seed) for the active
 * color scheme (dark or light). Read by screens through [AppColors].
 */
@Immutable
data class ThemeTokens(
    val background: Color,
    val surfaceDeep: Color,
    val surface: Color,
    val card: Color,
    val raised: Color,
    val hover: Color,
    val line: Color,
    val lineSoft: Color,
    val lineStrong: Color,
    val text: Color,
    val textDim: Color,
    val textMute: Color,
    val primary: Color,
    val onPrimary: Color,
    val activeContainer: Color,
    val onActiveContainer: Color,
    val field: Color,
    val active: Color,
    val positive: Color,
    val warm: Color,
    val caution: Color,
    val danger: Color,
    val errorContainer: Color,
    val onErrorContainer: Color,
    val onFill: Color,
    val scrim: Color,
    val dark: Boolean,
) {
    companion object {
        /** Fallback dark Material 3 tokens used before [resolveTheme] runs. */
        val DefaultDark = ThemeTokens(
            background = Color(0xFF141313),
            surfaceDeep = Color(0xFF1C1B1B),
            surface = Color(0xFF201F1F),
            card = Color(0xFF1C1B1B),
            raised = Color(0xFF2B2929),
            hover = Color(0xFF363434),
            line = Color(0xFF52443E),
            lineSoft = Color(0xFF372F2B),
            lineStrong = Color(0xFF9F8D85),
            text = Color(0xFFE6E1E0),
            textDim = Color(0xFFD7C2B9),
            textMute = Color(0xFFB7A69F),
            primary = Color(0xFFFFB59A),
            onPrimary = Color(0xFF5A1C00),
            activeContainer = Color(0xFF5C4034),
            onActiveContainer = Color(0xFFFFDBCE),
            field = Color(0xFF363434),
            active = Color(0xFFFFB59A),
            positive = Color(0xFFFFB59A),
            warm = Color(0xFFD5C68E),
            caution = Color(0xFFD5C68E),
            danger = Color(0xFFFFB4AB),
            errorContainer = Color(0xFF93000A),
            onErrorContainer = Color(0xFFFFDAD6),
            onFill = Color(0xFF5A1C00),
            scrim = Color.Black,
            dark = true,
        )

        /** Material 3 roles of a generated scheme (`materialSchemeOf`). */
        fun material(s: MaterialSchemeInfo): ThemeTokens {
            fun c(rgb: UInt) = colorOfRgb(rgb.toLong())
            val surface = c(s.surface)
            val variant = c(s.onSurfaceVariant)
            val primary = c(s.primary)
            val onPrimary = c(s.onPrimary)
            // Opaque blend so muted text stays consistent over any surface it is drawn on.
            val muted = lerp(variant, surface, 0.16f)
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
                textDim = variant,
                textMute = muted,
                primary = primary,
                onPrimary = onPrimary,
                activeContainer = c(s.secondaryContainer),
                onActiveContainer = c(s.onSecondaryContainer),
                field = c(s.surfaceContainerHighest),
                active = primary,
                positive = primary,
                warm = c(s.tertiary),
                caution = c(s.tertiary),
                danger = c(s.error),
                errorContainer = c(s.errorContainer),
                onErrorContainer = c(s.onErrorContainer),
                onFill = onPrimary,
                scrim = Color.Black,
                dark = s.dark,
            )
        }

        /** Interpolates colors between [a] and [b]; boolean dark polarity follows [b]. */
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
                textDim = l(a.textDim, b.textDim),
                textMute = l(a.textMute, b.textMute),
                primary = l(a.primary, b.primary),
                onPrimary = l(a.onPrimary, b.onPrimary),
                activeContainer = l(a.activeContainer, b.activeContainer),
                onActiveContainer = l(a.onActiveContainer, b.onActiveContainer),
                field = l(a.field, b.field),
                active = l(a.active, b.active),
                positive = l(a.positive, b.positive),
                warm = l(a.warm, b.warm),
                caution = l(a.caution, b.caution),
                danger = l(a.danger, b.danger),
                errorContainer = l(a.errorContainer, b.errorContainer),
                onErrorContainer = l(a.onErrorContainer, b.onErrorContainer),
                onFill = l(a.onFill, b.onFill),
                scrim = l(a.scrim, b.scrim),
                dark = b.dark,
            )
        }
    }
}

/**
 * The tokens of the app chrome ([tokens]) and of content drawn over artwork ([media]: the
 * full-screen player and detail heroes), which stays light-on-dark even when chrome is in Light mode.
 */
@Immutable
data class ResolvedTheme(val tokens: ThemeTokens, val media: ThemeTokens) {
    companion object {
        val Default = ResolvedTheme(ThemeTokens.DefaultDark, ThemeTokens.DefaultDark)

        fun lerp(a: ResolvedTheme, b: ResolvedTheme, t: Float): ResolvedTheme =
            ResolvedTheme(ThemeTokens.lerp(a.tokens, b.tokens, t), ThemeTokens.lerp(a.media, b.media, t))
    }
}

/** The token set the UI chrome is drawn with. */
val LocalTokens = compositionLocalOf { ThemeTokens.DefaultDark }

/** The token set for content over artwork (see [ResolvedTheme.media]). */
val LocalMediaTokens = compositionLocalOf { ThemeTokens.DefaultDark }
