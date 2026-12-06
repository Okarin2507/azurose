package dev.okarin.rustygrade.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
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
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.hud
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt
import uniffi.rustygrade_ffi.UsbDsdTransport
import uniffi.rustygrade_ffi.UsbHardwareVolumeDto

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
                "OPEN PARAMETRIC EQ",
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
                usbVol == null -> n("PEQ/REPLAYGAIN BYPASSED")
                abs(usbVol.replayGainDb) > 0.01f ->
                    "${n("PEQ BYPASSED")}$sep${n("RG")} ${String.format(Locale.US, "%+.1f dB", usbVol.replayGainDb)} HW"
                rgMode != "no" -> "${n("PEQ BYPASSED")}$sep${n("RG VIA DAC HW")}"
                else -> n("PEQ BYPASSED")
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
