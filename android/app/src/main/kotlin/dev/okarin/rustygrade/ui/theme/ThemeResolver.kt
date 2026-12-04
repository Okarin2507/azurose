package dev.okarin.rustygrade.ui.theme

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import uniffi.rustygrade_ffi.materialSchemeOf

/** `UiTheme` setting values (same as the desktop `native-settings.json`). */
object UiThemes {
    const val LONETRAIL = "lonetrail"
    const val MATERIAL = "material"
}

/** `ColorScheme` setting values. */
object ColorSchemes {
    const val SYSTEM = "system"
    const val DARK = "dark"
    const val LIGHT = "light"
}

/** The cover colors a theme is built from: Lonetrail uses them as accent and glow, Material as its seed. */
data class CoverColors(
    val accent: Color = Orbit.DefaultAccent,
    val glow: Color = Orbit.DefaultGlow,
    /** False for grayscale artwork: Material then uses the Orbit seed. */
    val vivid: Boolean = true,
)

/** The token sets the settings, the system preference and the playing cover call for (desktop `theme::resolve`). */
fun resolveTheme(uiTheme: String?, colorScheme: String?, systemDark: Boolean, cover: CoverColors): ResolvedTheme {
    if (uiTheme != UiThemes.MATERIAL) return ResolvedTheme.Lonetrail
    val dark = when (colorScheme) {
        ColorSchemes.DARK -> true
        ColorSchemes.LIGHT -> false
        else -> systemDark
    }
    val seed = (cover.accent.toArgb() and 0xFFFFFF).toUInt()
    val chrome = ThemeTokens.material(materialSchemeOf(seed, cover.vivid, dark))
    // Text over artwork keeps light-on-dark colors and takes its accents from the dark scheme.
    val media = if (dark) chrome else ThemeTokens.material(materialSchemeOf(seed, cover.vivid, true))
    return ResolvedTheme(chrome, media)
}

/**
 * [target], with a cross-fade from the previous theme whenever it changes (theme switch, light /
 * dark, or a new cover in Material), like the desktop `ThemeAnimator`. Jumps when motion is off.
 */
@Composable
fun animatedTheme(target: ResolvedTheme, motion: Boolean): ResolvedTheme {
    var from by remember { mutableStateOf(target) }
    var to by remember { mutableStateOf(target) }
    val progress = remember { Animatable(1f) }
    LaunchedEffect(target) {
        if (target == to) return@LaunchedEffect
        // Start from what is on screen now, so a change mid-fade doesn't jump.
        from = ResolvedTheme.lerp(from, to, progress.value)
        to = target
        progress.snapTo(0f)
        progress.animateTo(1f, if (motion) tween(Motion.ThemeFadeMs, easing = Motion.Ease.CubicInOut) else snap())
    }
    val t = progress.value
    return if (t >= 1f) to else ResolvedTheme.lerp(from, to, t)
}
