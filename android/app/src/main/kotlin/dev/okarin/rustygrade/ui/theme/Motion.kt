package dev.okarin.rustygrade.ui.theme

import android.content.ContentResolver
import android.database.ContentObserver
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/** Motion duration, easing, and stagger tokens shared across screens. */
object Motion {
    object Ease {
        val CubicOut: Easing = CubicBezierEasing(0.215f, 0.61f, 0.355f, 1f)
        val CubicInOut: Easing = CubicBezierEasing(0.645f, 0.045f, 0.355f, 1f)
    }

    /** Cover glow cross-fade duration. */
    const val AccentFadeMs = 400

    /** Cross-fade of the whole Material 3 token set (light / dark switch or new cover). */
    const val ThemeFadeMs = 400

    /** Press feedback in and out. */
    const val ReleaseMs = 180
    const val PressMs = 90

    /** Page entrance on list / grid screens. */
    const val PageEnterMs = 300

    /** Detail-screen hero (cover, backdrop) entrance. */
    const val HeroRevealMs = PageEnterMs + 120
    val PageEnterRise = 8.dp

    /** Window after a scope opens in which an item's first sight still plays its entrance. */
    const val EnterWindowMs = 700L

    /** Push / pop transition between screens. */
    const val ScreenMs = 280

    /** Grid / list item cascade: per-item delay and the index after which items arrive together. */
    const val StaggerMs = 28
    const val StaggerCap = 10

    /** A gap longer than this starts a fresh entrance burst (e.g. async results arriving). */
    const val AbsenceMs = 100

    /** Playing-dot pulse period. */
    const val PulseMs = 1100

    /** Cross-fade between player tabs (Cover / Lyrics / Queue). */
    const val TabFadeMs = 120

    /** Liquid reveal of the full player: open, close, and when the closing layer is removed. */
    const val PlayerOpenMs = 700
    const val PlayerCloseMs = 420
    const val PlayerExitDelayMs = 425
}

/**
 * Whether decorative motion runs. Off in Battery Saver and when the system animator duration
 * scale is 0 ("Remove animations"). Transitions then jump straight to their end state.
 */
val LocalMotionEnabled = compositionLocalOf { true }

/**
 * Whether the system "animator duration scale" is above 0. Observed live, so toggling "Remove
 * animations" applies without restarting the activity.
 */
@Composable
fun rememberSystemAnimationsOn(): Boolean {
    val resolver = LocalContext.current.contentResolver
    var on by remember(resolver) { mutableStateOf(readAnimationsOn(resolver)) }
    DisposableEffect(resolver) {
        val observer = object : ContentObserver(Handler(Looper.getMainLooper())) {
            override fun onChange(selfChange: Boolean) {
                on = readAnimationsOn(resolver)
            }
        }
        resolver.registerContentObserver(
            Settings.Global.getUriFor(Settings.Global.ANIMATOR_DURATION_SCALE),
            false,
            observer,
        )
        on = readAnimationsOn(resolver)
        onDispose { resolver.unregisterContentObserver(observer) }
    }
    return on
}

private fun readAnimationsOn(resolver: ContentResolver): Boolean =
    Settings.Global.getFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) > 0f

/** A cubic-out tween of [ms], or a snap when motion is off. */
fun <T> motionTween(
    ms: Int,
    enabled: Boolean,
    delayMs: Int = 0,
    easing: Easing = Motion.Ease.CubicOut,
): FiniteAnimationSpec<T> = if (enabled) tween(ms, delayMs, easing) else snap()
