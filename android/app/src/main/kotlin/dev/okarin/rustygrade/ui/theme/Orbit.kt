package dev.okarin.rustygrade.ui.theme

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import kotlin.math.pow

/** Orbit Terminal palette, adapted from `reference/theme.rs` for mobile contrast. Lonetrail's colors. */
object OrbitPalette {
    val Void = Color(0xFF08080A)
    val Panel = Color(0xFF121215)
    val PanelDeep = Color(0xFF0D0D10)
    val Card = Color(0xFF17171B)
    val Raised = Color(0xFF1D1D22)
    val Hover = Color(0xFF28282F)
    val Line = Color(0xFF34343C)
    val LineSoft = Color(0xFF25252B)
    val BorderStrong = Color(0xFF46464C)
    val Teal = Color(0xFF4FD6BE)

    /** Terminal "online" LED green. */
    val Green = Color(0xFF4ADE6B)
    val Orange = Color(0xFFFF6B35)
    val Gold = Color(0xFFE8C060)
    val Text = Color(0xFFF2EFE8)
    val TextSoft = Color(0xFFD5D2CA)
    val TextDim = Color(0xFFB5B2AA)
    val TextMute = Color(0xFF87847D)
    val Danger = Color(0xFFEF5B5B)
}

/**
 * The active theme's colors under their Lonetrail names, so screens keep reading `Orbit.Panel`
 * while the theme ([LocalTokens]) decides what a panel looks like. Composable: inside draw lambdas
 * or `remember` blocks, read the color in composition first.
 */
object Orbit {
    val Void: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.background
    val Panel: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.surface
    val PanelDeep: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.surfaceDeep
    val Card: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.card
    val Raised: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.raised
    val Hover: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.hover
    val Line: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.line
    val LineSoft: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.lineSoft
    val BorderStrong: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.lineStrong

    /** Healthy status, toggles, meters. */
    val Teal: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.positive

    /** Terminal "online" LED. */
    val Green: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.online

    /** Warm brand highlight. */
    val Orange: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.warm

    /** Selection, focus and "on" states. */
    val Gold: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.active

    /** Attention without an error (pending, degraded). */
    val Caution: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.caution
    val Text: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.text
    val TextSoft: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.textSoft
    val TextDim: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.textDim
    val TextMute: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.textMute
    val Danger: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.danger

    /** Text and glyphs on a filled [Gold] / [Teal] / [Danger] block. */
    val OnFill: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.onFill

    /** The filled primary action and the text on it. */
    val Primary: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.primary
    val OnPrimary: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.onPrimary

    /** Selected chips and toggles. */
    val ActiveContainer: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.activeContainer
    val OnActiveContainer: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.onActiveContainer
    val ActiveBorder: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.activeBorder
    val Field: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.field
    val Scrim: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.scrim

    /** Corner shapes of the active theme. */
    val Shapes: Radii @Composable @ReadOnlyComposable get() = LocalTokens.current.radius

    /** Whether Material 3 components are drawn (else Lonetrail's HUD look). */
    val IsMaterial: Boolean @Composable @ReadOnlyComposable get() = LocalTokens.current.isMaterial

    /** Orbit's default accent / glow when there is no (colorful) cover. */
    val DefaultAccent = Color(0xFFFF6B35)
    val DefaultGlow = Color(0xFFD95626)
}

/** The current accent (the playing cover's in Lonetrail, the scheme's primary in Material). */
val LocalAccent = compositionLocalOf { Orbit.DefaultAccent }

/** The ambient glow color that goes with the accent. */
val LocalGlow = compositionLocalOf { Orbit.DefaultGlow }

val Mono = FontFamily.Monospace
val Sans = FontFamily.SansSerif

private fun mono(size: Int, weight: FontWeight = FontWeight.Normal, tracking: Double = 0.0, lineHeight: Int = size + 4) =
    TextStyle(fontFamily = Mono, fontSize = size.sp, fontWeight = weight, letterSpacing = tracking.sp, lineHeight = lineHeight.sp)

private fun sans(size: Int, weight: FontWeight = FontWeight.Normal, lineHeight: Int = size + 6, tracking: Double = 0.0) =
    TextStyle(fontFamily = Sans, fontSize = size.sp, fontWeight = weight, lineHeight = lineHeight.sp, letterSpacing = tracking.sp)

private val OrbitTypography = Typography(
    displayLarge = mono(32, FontWeight.Bold, lineHeight = 38),
    displayMedium = mono(28, FontWeight.Bold, lineHeight = 34),
    displaySmall = mono(24, FontWeight.Bold, lineHeight = 30),
    headlineLarge = sans(24, FontWeight.Bold, lineHeight = 30),
    headlineMedium = sans(21, FontWeight.Bold, lineHeight = 27),
    headlineSmall = sans(18, FontWeight.Bold, lineHeight = 24),
    titleLarge = sans(17, FontWeight.Bold, lineHeight = 23),
    titleMedium = sans(15, FontWeight.SemiBold, lineHeight = 20),
    titleSmall = sans(13, FontWeight.SemiBold, lineHeight = 18),
    bodyLarge = sans(15, FontWeight.Normal, lineHeight = 22),
    bodyMedium = sans(14, FontWeight.Normal, lineHeight = 20),
    bodySmall = sans(12, FontWeight.Normal, lineHeight = 17),
    labelLarge = mono(12, FontWeight.Bold, 1.0, lineHeight = 16),
    labelMedium = mono(11, FontWeight.Bold, 0.8, lineHeight = 15),
    labelSmall = mono(10, FontWeight.Bold, 0.8, lineHeight = 14),
)

/** Material 3's type scale in the system sans (Roboto on Android, bundled on the desktop). */
private val MaterialTypography = Typography(
    displayLarge = sans(32, FontWeight.Normal, lineHeight = 40),
    displayMedium = sans(28, FontWeight.Normal, lineHeight = 36),
    displaySmall = sans(24, FontWeight.Normal, lineHeight = 32),
    headlineLarge = sans(24, FontWeight.Medium, lineHeight = 32),
    headlineMedium = sans(21, FontWeight.Medium, lineHeight = 28),
    headlineSmall = sans(18, FontWeight.Medium, lineHeight = 24),
    titleLarge = sans(18, FontWeight.Medium, lineHeight = 24),
    titleMedium = sans(16, FontWeight.Medium, lineHeight = 22, tracking = 0.15),
    titleSmall = sans(14, FontWeight.Medium, lineHeight = 20, tracking = 0.1),
    bodyLarge = sans(15, FontWeight.Normal, lineHeight = 22, tracking = 0.25),
    bodyMedium = sans(14, FontWeight.Normal, lineHeight = 20, tracking = 0.2),
    bodySmall = sans(12, FontWeight.Normal, lineHeight = 16, tracking = 0.3),
    labelLarge = sans(14, FontWeight.Medium, lineHeight = 20, tracking = 0.1),
    labelMedium = sans(12, FontWeight.Medium, lineHeight = 16, tracking = 0.4),
    labelSmall = sans(11, FontWeight.Medium, lineHeight = 16, tracking = 0.4),
)

/** Hard edges everywhere, like the desktop UI. */
private val SquareShapes = Shapes(
    extraSmall = RoundedCornerShape(0),
    small = RoundedCornerShape(0),
    medium = RoundedCornerShape(0),
    large = RoundedCornerShape(0),
    extraLarge = RoundedCornerShape(0),
)

private fun materialColorScheme(t: ThemeTokens, shownAccent: Color): ColorScheme {
    val base = if (t.dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = shownAccent,
        onPrimary = if (t.isMaterial) t.onPrimary else readableTextOn(shownAccent),
        secondary = t.positive,
        onSecondary = t.onFill,
        tertiary = t.warm,
        background = t.background,
        onBackground = t.text,
        surface = t.surface,
        onSurface = t.text,
        surfaceVariant = t.card,
        onSurfaceVariant = t.textDim,
        surfaceContainerLowest = t.background,
        surfaceContainerLow = t.surfaceDeep,
        surfaceContainer = t.raised,
        surfaceContainerHigh = t.raised,
        surfaceContainerHighest = t.hover,
        secondaryContainer = t.activeContainer,
        onSecondaryContainer = t.onActiveContainer,
        outline = t.line,
        outlineVariant = t.lineSoft,
        error = t.danger,
        scrim = t.scrim,
    )
}

/**
 * Provides the resolved theme: [theme] for the chrome and its media variant for content over
 * artwork, the cover [accent] / [glow], and a Material 3 scheme that follows the tokens so stock
 * components (sheets, menus, text selection) match.
 */
@Composable
fun OrbitTheme(
    theme: ResolvedTheme = ResolvedTheme.Lonetrail,
    accent: Color = Orbit.DefaultAccent,
    glow: Color = Orbit.DefaultGlow,
    content: @Composable () -> Unit,
) {
    val t = theme.tokens
    val shownAccent = t.accent ?: accent
    val scheme = remember(t, shownAccent) { materialColorScheme(t, shownAccent) }
    CompositionLocalProvider(
        LocalTokens provides t,
        LocalMediaTokens provides theme.media,
        LocalAccent provides shownAccent,
        LocalGlow provides glow,
    ) {
        MaterialTheme(
            colorScheme = scheme,
            typography = if (t.isMaterial) MaterialTypography else OrbitTypography,
            shapes = if (t.isMaterial) Shapes() else SquareShapes,
            content = content,
        )
    }
}

/**
 * Content drawn over cover art (the full-screen player, detail heroes): light-on-dark tokens in
 * every theme, with the media scheme's primary as accent, content color, and Material colorScheme
 * so ripples and text selection stay readable even when chrome is in Material Light.
 */
@Composable
fun OverArtwork(content: @Composable () -> Unit) {
    val media = LocalMediaTokens.current
    val accent = media.accent ?: LocalAccent.current
    val scheme = remember(media, accent) { materialColorScheme(media, accent) }
    MaterialTheme(colorScheme = scheme) {
        CompositionLocalProvider(
            LocalTokens provides media,
            LocalAccent provides accent,
            LocalContentColor provides media.text,
            content = content,
        )
    }
}

/** 400 ms ease-out-cubic, the fade the desktop `AccentAnimator` uses between covers. */
@Composable
fun animatedAccent(target: Color): State<Color> =
    animateColorAsState(target, tween(Motion.AccentFadeMs, easing = Motion.Ease.CubicOut), label = "accent")

fun Color.withAlpha(alpha: Float): Color = copy(alpha = alpha)

/** `0xRRGGBB` from the Rust palette to an opaque [Color]. */
fun colorOfRgb(rgb: Long): Color = Color(0xFF000000 or (rgb and 0xFFFFFF))

/** WCAG relative luminance of an sRGB color. */
fun relativeLuminance(c: Color): Float {
    fun lin(v: Float) = if (v <= 0.04045f) v / 12.92f else ((v + 0.055f) / 1.055f).pow(2.4f)
    return 0.2126f * lin(c.red) + 0.7152f * lin(c.green) + 0.0722f * lin(c.blue)
}

/** WCAG contrast ratio of two colors. */
fun contrastRatio(a: Color, b: Color): Float {
    val la = relativeLuminance(a)
    val lb = relativeLuminance(b)
    return (maxOf(la, lb) + 0.05f) / (minOf(la, lb) + 0.05f)
}

/** The text color (void or light) that reads better on [bg]. */
fun readableTextOn(bg: Color): Color =
    if (contrastRatio(bg, OrbitPalette.Void) >= contrastRatio(bg, OrbitPalette.Text)) OrbitPalette.Void else OrbitPalette.Text

/**
 * Keeps [accent] when it meets [minContrast] on [bg]; otherwise moves it toward the text color
 * that reads on [bg] (lighter on dark surfaces, darker on light ones).
 */
fun readableAccentOn(bg: Color, accent: Color, minContrast: Float = 4.5f): Color {
    if (contrastRatio(bg, accent) >= minContrast) return accent
    val toward = readableTextOn(bg)
    for (step in 1..10) {
        val candidate = lerp(accent, toward, step / 10f)
        if (contrastRatio(bg, candidate) >= minContrast) return candidate
    }
    return toward
}

/** [readableAccentOn] memoized per (bg, accent): the contrast search runs once per accent change. */
@Composable
fun rememberReadableAccentOn(bg: Color, accent: Color = LocalAccent.current): Color =
    remember(bg, accent) { readableAccentOn(bg, accent) }

/**
 * Hair spaces between the characters of a short static header (the desktop `tracked()`): wide HUD
 * labels in Lonetrail, a plain sentence-case label in Material. Never apply it to user metadata.
 */
@Composable
@ReadOnlyComposable
fun tracked(s: String): String =
    if (LocalTokens.current.isMaterial) Labels.sentence(s) else s.toList().joinToString(" ")
