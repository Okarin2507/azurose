package dev.okarin.rustygrade.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.dp
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.withAlpha
import kotlin.math.round

private val ThumbRadius = 7.dp

/** Material 3 slider with rounded track, optional step dots, circular thumb, and TalkBack semantics. */
@Composable
fun AppSlider(
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    onValueChangeFinished: (() -> Unit)? = null,
    steps: Int = 0,
    accent: Color = AppColors.Primary,
    contentDescription: String? = null,
) {
    val span = (valueRange.endInclusive - valueRange.start).coerceAtLeast(1e-6f)
    val clampedValue = value.coerceIn(valueRange.start, valueRange.endInclusive)
    val fraction = ((clampedValue - valueRange.start) / span).coerceIn(0f, 1f)
    val latestOnChange by rememberUpdatedState(onValueChange)
    val latestOnFinished by rememberUpdatedState(onValueChangeFinished)
    val activeTrackBg = AppColors.ActiveContainer
    val activeDotColor = AppColors.OnPrimary.withAlpha(0.6f)
    val inactiveDotColor = AppColors.OnActiveContainer.withAlpha(0.45f)

    fun snapFraction(raw: Float): Float {
        val clamped = raw.coerceIn(0f, 1f)
        return if (steps > 0) {
            val segments = steps + 1
            round(clamped * segments) / segments.toFloat()
        } else {
            clamped
        }
    }

    fun mapOffsetToValue(x: Float, width: Float, insetPx: Float): Float {
        val usable = (width - insetPx * 2f).coerceAtLeast(1f)
        val raw = (x - insetPx) / usable
        return valueRange.start + snapFraction(raw) * span
    }

    Canvas(
        modifier
            .fillMaxWidth()
            .height(Dimens.Touch)
            .semantics(mergeDescendants = true) {
                if (contentDescription != null) this.contentDescription = contentDescription
                progressBarRangeInfo = ProgressBarRangeInfo(clampedValue, valueRange, steps)
                setProgress { target ->
                    val raw = ((target - valueRange.start) / span).coerceIn(0f, 1f)
                    val snappedValue = valueRange.start + snapFraction(raw) * span
                    if (snappedValue == clampedValue) {
                        false
                    } else {
                        latestOnChange(snappedValue)
                        latestOnFinished?.invoke()
                        true
                    }
                }
            }
            .pointerInput(valueRange, steps) {
                val insetPx = ThumbRadius.toPx() + Dimens.Stroke.toPx()
                detectTapGestures { offset ->
                    latestOnChange(mapOffsetToValue(offset.x, size.width.toFloat(), insetPx))
                    latestOnFinished?.invoke()
                }
            }
            .pointerInput(valueRange, steps) {
                val insetPx = ThumbRadius.toPx() + Dimens.Stroke.toPx()
                detectHorizontalDragGestures(
                    onDragStart = { offset ->
                        latestOnChange(mapOffsetToValue(offset.x, size.width.toFloat(), insetPx))
                    },
                    onHorizontalDrag = { change, _ ->
                        change.consume()
                        latestOnChange(mapOffsetToValue(change.position.x, size.width.toFloat(), insetPx))
                    },
                    onDragEnd = { latestOnFinished?.invoke() },
                    onDragCancel = { latestOnFinished?.invoke() },
                )
            },
    ) {
        val thumbR = ThumbRadius.toPx()
        val inset = thumbR + Dimens.Stroke.toPx()
        val trackH = 4.dp.toPx()
        val usableW = (size.width - inset * 2f).coerceAtLeast(1f)
        val trackTop = (size.height - trackH) / 2f
        val fillW = usableW * fraction

        val r = CornerRadius(trackH / 2f, trackH / 2f)
        drawRoundRect(activeTrackBg, Offset(inset, trackTop), Size(usableW, trackH), r)
        if (fillW > 0.5f) {
            drawRoundRect(accent, Offset(inset, trackTop), Size(fillW, trackH), r)
        }
        if (steps in 1..24) {
            val segments = steps + 1
            val dotR = 1.5.dp.toPx()
            val cy = size.height / 2f
            for (i in 0..segments) {
                val tx = inset + usableW * (i / segments.toFloat())
                val active = i / segments.toFloat() <= fraction + 0.001f
                drawCircle(if (active) activeDotColor else inactiveDotColor, radius = dotR, center = Offset(tx, cy))
            }
        }
        val thumbCx = inset + fillW
        val thumbCy = size.height / 2f
        drawCircle(accent, radius = thumbR, center = Offset(thumbCx, thumbCy))
    }
}
