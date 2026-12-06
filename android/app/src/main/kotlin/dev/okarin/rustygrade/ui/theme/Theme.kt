package dev.okarin.rustygrade.ui.theme

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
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

/**
 * The active Material 3 theme's colors and shapes, read from [LocalTokens].
 * Inside draw lambdas or `remember` blocks, read the color in composition first.
 */
object AppColors {
    val Background: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.background
    val Surface: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.surface
    val SurfaceDeep: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.surfaceDeep
    val Card: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.card
    val Raised: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.raised
    val Hover: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.hover
    val Line: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.line
    val LineSoft: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.lineSoft
    val LineStrong: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.lineStrong

    val Positive: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.positive
    val Warm: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.warm
    val Active: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.active

    val Text: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.text
    val TextDim: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.textDim
    val TextMute: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.textMute
    val Error: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.danger
    val ErrorContainer: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.errorContainer
    val OnErrorContainer: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.onErrorContainer
    val OnFill: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.onFill

    val Primary: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.primary
    val OnPrimary: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.onPrimary

    val ActiveContainer: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.activeContainer
    val OnActiveContainer: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.onActiveContainer
    val Field: Color @Composable @ReadOnlyComposable get() = LocalTokens.current.field
    val Dark: Boolean @Composable @ReadOnlyComposable get() = LocalTokens.current.dark

    /** Default cover seed accent and glow when there is no colorful cover art. */
    val DefaultAccent = Color(0xFFFF6B35)
    val DefaultGlow = Color(0xFFD95626)

    /** Dark and light contrast endpoints for WCAG contrast fallback calculations. */
    val DarkInk = Color(0xFF141313)
    val LightInk = Color(0xFFE6E1E0)
}

/** The active Material 3 scheme's primary accent. */
val LocalAccent = compositionLocalOf { AppColors.DefaultAccent }

/** The ambient glow color derived from the playing cover. */
val LocalGlow = compositionLocalOf { AppColors.DefaultGlow }

val Mono = FontFamily.Monospace
val Sans = FontFamily.SansSerif

private fun sans(size: Int, weight: FontWeight = FontWeight.Normal, lineHeight: Int = size + 6, tracking: Double = 0.0) =
    TextStyle(fontFamily = Sans, fontSize = size.sp, fontWeight = weight, lineHeight = lineHeight.sp, letterSpacing = tracking.sp)

/** Material 3 type scale in the system sans font. */
val MaterialTypography = Typography(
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

private fun materialColorScheme(t: ThemeTokens): ColorScheme {
    val base = if (t.dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = t.primary,
        onPrimary = t.onPrimary,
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
        errorContainer = t.errorContainer,
        onErrorContainer = t.onErrorContainer,
        scrim = t.scrim,
    )
}

/**
 * Provides the resolved Material 3 theme: [theme] for the chrome and its dark media variant for
 * content drawn over artwork, plus [glow] and a matching Material 3 [ColorScheme].
 */
@Composable
fun RustygradeTheme(
    theme: ResolvedTheme = ResolvedTheme.Default,
    glow: Color = AppColors.DefaultGlow,
    content: @Composable () -> Unit,
) {
    val t = theme.tokens
    val scheme = remember(t) { materialColorScheme(t) }
    MaterialTheme(
        colorScheme = scheme,
        typography = MaterialTypography,
        shapes = Shapes(),
    ) {
        CompositionLocalProvider(
            LocalTokens provides t,
            LocalMediaTokens provides theme.media,
            LocalAccent provides t.primary,
            LocalGlow provides glow,
            // Material 3 ripples derive from LocalContentColor; provide t.text so Dark ripples are light.
            LocalContentColor provides t.text,
            content = content,
        )
    }
}

/**
 * Content drawn over cover art (the full-screen player, detail heroes): stays light-on-dark with
 * the dark media scheme's tokens and Material `colorScheme` so ripples, text, and selection stay
 * readable even when chrome is in Light mode.
 */
@Composable
fun OverArtwork(content: @Composable () -> Unit) {
    val media = LocalMediaTokens.current
    val scheme = remember(media) { materialColorScheme(media) }
    MaterialTheme(colorScheme = scheme) {
        CompositionLocalProvider(
            LocalTokens provides media,
            LocalAccent provides media.primary,
            LocalContentColor provides media.text,
            content = content,
        )
    }
}

/** 400 ms ease-out-cubic fade between cover glow colors. */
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

/** The text color (dark or light) that reads better on [bg]. */
fun readableTextOn(bg: Color): Color =
    if (contrastRatio(bg, AppColors.DarkInk) >= contrastRatio(bg, AppColors.LightInk)) AppColors.DarkInk else AppColors.LightInk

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

/** [readableAccentOn] memoized per `(bg, accent)`: the contrast search runs once per accent change. */
@Composable
fun rememberReadableAccentOn(bg: Color, accent: Color = LocalAccent.current): Color =
    remember(bg, accent) { readableAccentOn(bg, accent) }
