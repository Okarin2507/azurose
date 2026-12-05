package dev.okarin.rustygrade.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableFloatState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.media.BatteryOptimization
import dev.okarin.rustygrade.media.PlaybackHub
import dev.okarin.rustygrade.media.UsbDsdMode
import dev.okarin.rustygrade.media.UsbStatus
import dev.okarin.rustygrade.media.dsd.Dsd
import dev.okarin.rustygrade.ui.components.Divider
import dev.okarin.rustygrade.ui.components.OrbitButton
import dev.okarin.rustygrade.ui.components.OrbitChip
import dev.okarin.rustygrade.ui.components.OrbitSlider
import dev.okarin.rustygrade.ui.icons.OrbitIcons
import dev.okarin.rustygrade.ui.screens.Caption
import dev.okarin.rustygrade.ui.screens.SettingLabel
import dev.okarin.rustygrade.ui.screens.ToggleRow
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.hud
import dev.okarin.rustygrade.ui.theme.withAlpha
import java.util.Locale
import kotlin.math.abs
import kotlin.math.round
import kotlin.math.roundToInt
import uniffi.rustygrade_ffi.UsbDsdTransport
import uniffi.rustygrade_ffi.UsbHardwareVolumeDto
import uniffi.rustygrade_ffi.eqPlan
import uniffi.rustygrade_ffi.eqPresets

private val EQ_BAND_LABELS = listOf("32 Hz", "64 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz")
private const val EQ_BAND_COUNT = 10
private const val EQ_MAX_DB = 12f

private fun normalizedGains(raw: List<Double>): List<Float> =
    List(EQ_BAND_COUNT) { i ->
        val v = raw.getOrNull(i)?.toFloat() ?: 0f
        if (v.isFinite()) v.coerceIn(-EQ_MAX_DB, EQ_MAX_DB) else 0f
    }

/**
 * Compact 10-band EQ response curve preview (±12 dB, clipped cleanly to plot bounds like desktop
 * `0f550cc`). Shows a subtle 0 dB axis, band grid lines, smooth curve and node dots.
 */
@Composable
fun EqCurvePreview(
    gainsDb: List<Float>,
    enabled: Boolean,
    modifier: Modifier = Modifier,
) {
    val shape = Orbit.Shapes.card
    val isMaterial = Orbit.IsMaterial
    val bg = if (isMaterial) Orbit.Void else Orbit.Card
    val grid = Orbit.LineSoft
    val zeroLine = Orbit.Line
    val curveColor = if (enabled) Orbit.Teal else Orbit.TextMute
    val fillTop = curveColor.withAlpha(if (enabled) 0.24f else 0.08f)
    val fillBottom = curveColor.withAlpha(0f)

    Box(
        modifier
            .fillMaxWidth()
            .clip(shape)
            .background(bg, shape)
            .border(BorderStroke(Dimens.Stroke, grid), shape)
            .padding(horizontal = Space.M, vertical = Space.S)
            // The curve geometry is cached: only a gain, color or size change rebuilds it.
            .drawWithCache {
                val w = size.width
                val h = size.height
                if (w <= 2f || h <= 2f) return@drawWithCache onDrawBehind {}
                val midY = h / 2f
                val strokeW = 2.dp.toPx()
                val hair = Dimens.Stroke.toPx()
                val count = EQ_BAND_COUNT
                val pts = Array(count) { i ->
                    val x = w * (i / (count - 1).toFloat())
                    val g = if (enabled) gainsDb.getOrElse(i) { 0f }.coerceIn(-EQ_MAX_DB, EQ_MAX_DB) else 0f
                    val y = midY - (g / EQ_MAX_DB) * (h * 0.44f)
                    Offset(x, y)
                }
                val curve = Path().apply {
                    moveTo(pts[0].x, pts[0].y)
                    for (i in 0 until count - 1) {
                        val p0 = pts[(i - 1).coerceAtLeast(0)]
                        val p1 = pts[i]
                        val p2 = pts[i + 1]
                        val p3 = pts[(i + 2).coerceAtMost(count - 1)]
                        val c1x = p1.x + (p2.x - p0.x) / 6f
                        val c1y = (p1.y + (p2.y - p0.y) / 6f).coerceIn(0f, h)
                        val c2x = p2.x - (p3.x - p1.x) / 6f
                        val c2y = (p2.y - (p3.y - p1.y) / 6f).coerceIn(0f, h)
                        cubicTo(c1x, c1y, c2x, c2y, p2.x, p2.y)
                    }
                }
                val fill = Path().apply {
                    addPath(curve)
                    lineTo(pts.last().x, midY)
                    lineTo(pts.first().x, midY)
                    close()
                }
                val fillBrush = Brush.verticalGradient(listOf(fillTop, fillBottom), startY = 0f, endY = h)
                val nodeR = 2.5.dp.toPx()
                onDrawBehind {
                    clipRect {
                        // Subtle horizontal guide lines (+6, 0, -6 dB) and vertical band columns.
                        drawLine(grid, Offset(0f, h * 0.25f), Offset(w, h * 0.25f), strokeWidth = hair)
                        drawLine(zeroLine, Offset(0f, midY), Offset(w, midY), strokeWidth = hair)
                        drawLine(grid, Offset(0f, h * 0.75f), Offset(w, h * 0.75f), strokeWidth = hair)
                        for (i in 1 until count - 1) {
                            drawLine(grid.withAlpha(0.55f), Offset(pts[i].x, 0f), Offset(pts[i].x, h), strokeWidth = hair)
                        }
                        drawPath(fill, fillBrush)
                        drawPath(
                            curve,
                            curveColor,
                            style = Stroke(width = strokeW, cap = StrokeCap.Round, join = StrokeJoin.Round),
                        )
                        for (p in pts) {
                            drawCircle(curveColor, radius = nodeR, center = p)
                        }
                    }
                }
            },
    )

}

/**
 * Quick equalizer controls for the player sound sheet (mirrors desktop `0f550cc` sound popup):
 * toggle, response curve preview, preset picker and a button to open Settings → Equalizer.
 */
@Composable
fun EqQuickControls(onOpenFullEditor: (() -> Unit)? = null) {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val usb by PlaybackHub.usb.collectAsStateWithLifecycle()
    val presets = remember { eqPresets() }
    val s = settings ?: return
    val bitPerfectActive = usb is UsbStatus.Active
    val gains = remember(s.eqGains) { normalizedGains(s.eqGains) }
    val active = s.eqEnabled && !bitPerfectActive
    val isCustom = s.eqPreset.equals("CUSTOM", ignoreCase = true)

    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
        ToggleRow(
            "EQUALIZER",
            s.eqEnabled,
            { env.library.setEq(it, s.eqPreset) },
            caption = if (bitPerfectActive) "Bypassed during Direct USB bit-perfect playback." else null,
        )
        EqCurvePreview(
            gainsDb = gains,
            enabled = active,
            modifier = Modifier.height(68.dp),
        )
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
            presets.forEach { preset ->
                OrbitChip(
                    label = preset.name.uppercase(),
                    active = s.eqEnabled && s.eqPreset.equals(preset.name, ignoreCase = true),
                    onClick = { env.library.setEq(true, preset.name) },
                )
            }
            if (isCustom) {
                OrbitChip(
                    label = "CUSTOM",
                    active = s.eqEnabled,
                    onClick = { onOpenFullEditor?.invoke() },
                )
            }
        }
        if (onOpenFullEditor != null) {
            OrbitButton(
                "OPEN FULL EQUALIZER",
                onClick = onOpenFullEditor,
                modifier = Modifier.fillMaxWidth(),
                icon = OrbitIcons.Sliders,
            )
        }
    }
}

/** Full 10-band graphic equalizer editor for Settings → Equalizer (mirrors desktop `0f550cc`). */
@Composable
fun FullEqualizerEditor() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val usb by PlaybackHub.usb.collectAsStateWithLifecycle()
    val presets = remember { eqPresets() }
    val s = settings ?: return
    val bitPerfectActive = usb is UsbStatus.Active

    // One state per band: dragging a slider touches only that band's row, the curve and the preamp.
    val bandStates = remember(s.eqGains, s.eqPreset) {
        val initial = normalizedGains(s.eqGains)
        List(EQ_BAND_COUNT) { mutableFloatStateOf(initial[it]) }
    }
    val active = s.eqEnabled && !bitPerfectActive
    fun commitGains() = env.library.setEqGains(true, bandStates.map { it.floatValue.toDouble() }, "CUSTOM")
    val isCustom = s.eqPreset.equals("CUSTOM", ignoreCase = true)

    Column(verticalArrangement = Arrangement.spacedBy(Space.M)) {
        ToggleRow(
            "EQ 10-BAND",
            s.eqEnabled,
            { env.library.setEq(it, s.eqPreset) },
            caption = if (bitPerfectActive) {
                "Bypassed while Direct USB bit-perfect output is active."
            } else {
                "10-band graphic EQ (±12 dB) with automatic headroom preamp."
            },
        )
        EqCurveSection(bandStates, active)
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                hud("PRESET: ${s.eqPreset.uppercase()}"),
                color = if (active) Orbit.Teal else Orbit.TextDim,
                style = OrbitType.Hud,
            )
            EqPreampText(bandStates, s.eqEnabled, bitPerfectActive)
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
            presets.forEach { preset ->
                OrbitChip(
                    label = preset.name.uppercase(),
                    active = s.eqPreset.equals(preset.name, ignoreCase = true),
                    onClick = { env.library.setEq(true, preset.name) },
                )
            }
            if (isCustom) {
                OrbitChip(label = "CUSTOM", active = true, onClick = {})
            }
        }
        Divider()
        Column(verticalArrangement = Arrangement.spacedBy(Space.Xs)) {
            for (band in 0 until EQ_BAND_COUNT) {
                EqBandRow(band, bandStates[band], active, onCommit = ::commitGains)
            }
        }
        OrbitButton(
            "RESET FLAT",
            onClick = { env.library.setEq(s.eqEnabled, "FLAT") },
            modifier = Modifier.fillMaxWidth(),
            icon = OrbitIcons.Refresh,
        )
    }
}

/** The live response curve: the only reader of every band state besides the preamp line. */
@Composable
private fun EqCurveSection(states: List<MutableFloatState>, active: Boolean) {
    val gains = states.map { it.floatValue }
    EqCurvePreview(
        gainsDb = gains,
        enabled = active,
        modifier = Modifier.height(112.dp),
    )
}

/** Headroom preamp readout, isolated from the band rows so only it recomposes on a drag. */
@Composable
private fun EqPreampText(states: List<MutableFloatState>, eqEnabled: Boolean, bitPerfectActive: Boolean) {
    val gains = states.map { it.floatValue.toDouble() }
    val plan = remember(eqEnabled, bitPerfectActive, gains) {
        eqPlan(eqEnabled, bitPerfectActive, gains)
    }
    Text(
        String.format(Locale.US, "%s %+.1f dB", hud("PREAMP"), plan.preampDb),
        color = if (plan.preampDb < -0.05f) Orbit.Gold else Orbit.TextDim,
        style = OrbitType.Numeric,
    )
}

/** One band slider; it reads and writes only its own state, so other bands never recompose. */
@Composable
private fun EqBandRow(
    band: Int,
    state: MutableFloatState,
    active: Boolean,
    onCommit: () -> Unit,
) {
    val gain = state.floatValue
    Row(
        Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.S),
    ) {
        Text(
            EQ_BAND_LABELS[band],
            modifier = Modifier.width(50.dp),
            color = Orbit.TextDim,
            style = OrbitType.Numeric,
        )
        OrbitSlider(
            value = gain,
            valueRange = -EQ_MAX_DB..EQ_MAX_DB,
            accent = if (active) Orbit.Teal else Orbit.TextMute,
            contentDescription = "${EQ_BAND_LABELS[band]} band gain",
            onValueChange = { raw ->
                state.floatValue = (round(raw * 2f) / 2f).coerceIn(-EQ_MAX_DB, EQ_MAX_DB)
            },
            onValueChangeFinished = onCommit,
            modifier = Modifier.weight(1f),
        )
        Text(
            String.format(Locale.US, "%+.1f", gain),
            modifier = Modifier.widthIn(min = 44.dp),
            color = when {
                !active -> Orbit.TextMute
                abs(gain) > 0.05f -> Orbit.Teal
                else -> Orbit.TextDim
            },
            style = OrbitType.Numeric,
            textAlign = TextAlign.End,
        )
    }
}

/** ReplayGain mode picker (Off / Track / Album). */
@Composable
fun ReplayGainControl() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val s = settings ?: return
    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
        SettingLabel("REPLAYGAIN")
        Row(horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
            listOf("no" to "OFF", "track" to "TRACK", "album" to "ALBUM").forEach { (mode, label) ->
                OrbitChip(label, active = s.replayGain == mode, onClick = { env.library.setReplayGain(mode) })
            }
        }
    }
}

/** Crossfade length 0..12 s (0 = off); applied when the slider is released. */
@Composable
fun CrossfadeControl() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val s = settings ?: return
    var seconds by remember(s.crossfadeSeconds) { mutableFloatStateOf(s.crossfadeSeconds.toFloat()) }
    val value = seconds.roundToInt().coerceIn(0, 12)

    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            SettingLabel("CROSSFADE", Modifier.weight(1f))
            Text(
                if (value == 0) hud("OFF") else if (Orbit.IsMaterial) "$value s" else "$value S",
                color = if (value == 0) Orbit.TextDim else Orbit.Teal,
                style = OrbitType.Numeric,
            )
        }
        OrbitSlider(
            value = seconds,
            valueRange = 0f..12f,
            steps = 11,
            accent = Orbit.Teal,
            contentDescription = "Crossfade duration",
            onValueChange = { seconds = it },
            onValueChangeFinished = {
                val chosen = seconds.roundToInt().coerceIn(0, 12)
                env.library.setCrossfadeSeconds(chosen) // saves, refreshes the settings flow and the service
            },
        )
        Caption("Gapless albums stay untouched; off in Direct USB.")
    }
}

/** Direct USB DAC bit-perfect toggle and hardware status readout (hardware names stay verbatim). */
@Composable
fun UsbDacControl() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val usb by PlaybackHub.usb.collectAsStateWithLifecycle()
    val usbVol by PlaybackHub.usbVolume.collectAsStateWithLifecycle()
    val s = settings ?: return
    val material = Orbit.IsMaterial

    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
        ToggleRow(
            "DIRECT USB DAC",
            s.usbBitPerfect,
            { env.library.setUsbBitPerfect(it) },
            caption = "Bit-perfect UAC1/UAC2 output. ReplayGain via DAC hardware.",
        )
        Text(
            usbLabel(usb, usbVol, s.replayGain, material),
            color = when (usb) {
                is UsbStatus.Active -> Orbit.Teal
                is UsbStatus.Ready, is UsbStatus.PermissionRequired, is UsbStatus.UnsupportedRate -> Orbit.Gold
                is UsbStatus.Failed -> Orbit.Danger
                else -> Orbit.TextDim
            },
            style = OrbitType.Hud,
        )
        if (usb is UsbStatus.PermissionRequired) {
            OrbitButton(
                "GRANT USB ACCESS",
                onClick = { env.playback.requestUsbPermission() },
                primary = true,
            )
        }
        usbNote(usb, usbVol)?.let { Text(it, color = Orbit.TextDim, style = OrbitType.Body) }
        if (s.usbBitPerfect) UsbAdvancedSettings(s.usbDsdMode, s.usbWarmupMs, s.usbKeepAlive)
    }
}

/** Shared output controls for Settings → General → Audio (ReplayGain, Direct USB DAC, Crossfade). */
@Composable
fun AudioOutputSettings(onOpenEqualizer: (() -> Unit)? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.M)) {
        if (onOpenEqualizer != null) {
            OrbitButton(
                "OPEN 10-BAND EQUALIZER",
                onClick = onOpenEqualizer,
                modifier = Modifier.fillMaxWidth(),
                icon = OrbitIcons.Sliders,
            )
            Divider()
        }
        ReplayGainControl()
        Divider()
        UsbDacControl()
        Divider()
        CrossfadeControl()
    }
}

/** DSD output, start-up silence and background protection of the Direct USB driver. */
@Composable
private fun UsbAdvancedSettings(dsdMode: String, warmupMs: Int, keepAlive: Boolean) {
    val env = LocalEnv.current
    val context = LocalContext.current
    var batteryUnrestricted by remember { mutableStateOf(BatteryOptimization.isIgnoring(context)) }
    // Coming back from the system battery screen: show the new state.
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        batteryUnrestricted = BatteryOptimization.isIgnoring(context)
    }

    SettingLabel("DSD OUTPUT")
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(Space.Compact),
    ) {
        listOf(
            UsbDsdMode.AUTO to "AUTO",
            UsbDsdMode.NATIVE to "NATIVE",
            UsbDsdMode.DOP to "DoP",
            UsbDsdMode.PCM to "PCM",
        ).forEach { (mode, label) ->
            OrbitChip(label, active = dsdMode == mode.key, onClick = { env.library.setUsbDsdMode(mode.key) })
        }
    }
    Text(
        when (UsbDsdMode.parse(dsdMode)) {
            UsbDsdMode.AUTO -> "Native DSD when the DAC has it, otherwise decoded to PCM."
            UsbDsdMode.NATIVE -> "Native DSD only; DACs without it get PCM."
            UsbDsdMode.DOP -> "DSD over PCM. Only for DACs that support DoP: others play it as noise."
            UsbDsdMode.PCM -> "Always decode DSD to PCM at a rate the DAC runs natively."
        },
        color = Orbit.TextDim,
        style = OrbitType.Body,
    )

    SettingLabel("START-UP SILENCE")
    Row(
        Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(Space.Compact),
    ) {
        listOf(0 to "OFF", 150 to "150 MS", 300 to "300 MS", 500 to "500 MS", 1000 to "1 S").forEach { (ms, label) ->
            OrbitChip(label, active = warmupMs == ms, onClick = { env.library.setUsbWarmupMs(ms) })
        }
    }
    Text(
        "Silence sent while the DAC locks to a new rate, so it does not swallow the first notes. " +
            "The DAC is also muted during the switch to avoid clicks. DSD uses twice as long.",
        color = Orbit.TextDim,
        style = OrbitType.Body,
    )

    ToggleRow(
        "BACKGROUND KEEP-ALIVE",
        keepAlive,
        { env.library.setUsbKeepAlive(it) },
        caption = "Inaudible system audio while Direct USB plays, so the phone does not kill or throttle playback.",
    )
    if (!batteryUnrestricted) {
        Text(
            "Battery optimization is on for Rustygrade: it may stop playback with the screen off. " +
                (BatteryOptimization.oemHint() ?: "Set battery usage to Unrestricted."),
            color = Orbit.Gold,
            style = OrbitType.Body,
        )
        OrbitButton("BATTERY SETTINGS", onClick = { BatteryOptimization.openSettings(context) })
    }
}

/** `DSD64` for DSD rates, `44.1 kHz` for PCM. */
private fun rateLabel(rateHz: Int): String = if (Dsd.isDsdRate(rateHz)) Dsd.label(rateHz) else formatKhz(rateHz)
private fun formatKhz(rateHz: Int): String =
    if (rateHz % 1000 == 0) "${rateHz / 1000} kHz" else "%.1f kHz".format(Locale.US, rateHz / 1000.0)

/** Hardware/device names are kept verbatim (desktop `8768ade`); only static labels adapt per theme. */
private fun usbLabel(status: UsbStatus, usbVol: UsbHardwareVolumeDto?, rgMode: String, material: Boolean): String {
    val sep = if (material) " · " else " // "
    fun w(s: String) = dev.okarin.rustygrade.ui.theme.Labels.hud(s, material)
    fun n(s: String) = dev.okarin.rustygrade.ui.theme.Labels.hudNext(s, material)
    return when (status) {
        UsbStatus.Off -> w("USB: OFF")
        UsbStatus.NoDevice -> w("USB: NO DAC CONNECTED")
        is UsbStatus.PermissionRequired -> "USB: ${status.device}$sep${n("PERMISSION REQUIRED")}"
        is UsbStatus.Ready ->
            "USB: ${status.uacVersion} ${n("DIRECT READY")}$sep${status.device}$sep${n("WAITING FOR PLAYBACK")}"
        is UsbStatus.Active -> {
            val fb = if (status.hasFeedback) "+FB" else ""
            val dspNote = when {
                usbVol == null -> n("EQ/REPLAYGAIN BYPASSED")
                abs(usbVol.replayGainDb) > 0.01f ->
                    "${n("EQ BYPASSED")}$sep${n("RG")} ${String.format(Locale.US, "%+.1f dB", usbVol.replayGainDb)} HW"
                rgMode != "no" -> "${n("EQ BYPASSED")}$sep${n("RG VIA DAC HW")}"
                else -> n("EQ BYPASSED")
            }
            val rate = if (material) formatKhz(status.sampleRate) else formatKhz(status.sampleRate).uppercase()
            val bits = if (material) "${status.bitResolution}-bit" else "${status.bitResolution}-BIT"
            val format = when (status.dsdTransport) {
                UsbDsdTransport.NATIVE -> "${n("NATIVE")} ${Dsd.label(status.dsdRate)}"
                UsbDsdTransport.DOP -> "DoP ${Dsd.label(status.dsdRate)} @ $rate"
                null -> "$rate$sep$bits"
            }
            "USB: ${n("BIT-PERFECT")} (${status.uacVersion} ${status.syncMode}$fb)$sep${status.device}$sep$format$sep$dspNote"
        }
        is UsbStatus.UnsupportedRate -> {
            val rate = if (material) rateLabel(status.trackRate) else rateLabel(status.trackRate).uppercase()
            "USB: ${status.device}$sep$rate ${n("NOT SUPPORTED BY DAC")}$sep${n("SYSTEM OUTPUT")}"
        }
        is UsbStatus.Failed -> "${w("USB: FAILED")}$sep${status.reason}"
    }
}

private fun usbNote(status: UsbStatus, usbVol: UsbHardwareVolumeDto?): String? = when (status) {
    is UsbStatus.PermissionRequired -> "Allow USB access to claim the DAC directly."
    is UsbStatus.Ready -> {
        val rates = status.supportedRates.takeIf { it.isNotEmpty() }?.joinToString(", ") { formatKhz(it) }
        rates?.let { "DAC rates: $it." }
    }
    is UsbStatus.Active ->
        if (usbVol != null) {
            "AudioFlinger bypassed. Volume & ReplayGain via DAC hardware."
        } else {
            "AudioFlinger bypassed. Fixed DAC level (ReplayGain off)."
        }
    is UsbStatus.UnsupportedRate -> {
        val rates = status.supportedRates.takeIf { it.isNotEmpty() }?.joinToString(", ") { formatKhz(it) } ?: "unknown"
        "${rateLabel(status.trackRate)} unsupported by DAC ($rates). Using system output."
    }
    else -> null
}
