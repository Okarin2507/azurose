package dev.okarin.rustygrade.ui

import android.content.Context
import android.net.Uri
import android.os.SystemClock
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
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
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.media.PlaybackHub
import dev.okarin.rustygrade.media.UsbStatus
import dev.okarin.rustygrade.ui.components.ConfirmDialog
import dev.okarin.rustygrade.ui.components.Divider
import dev.okarin.rustygrade.ui.components.IconTap
import dev.okarin.rustygrade.ui.components.Kicker
import dev.okarin.rustygrade.ui.components.OrbitButton
import dev.okarin.rustygrade.ui.components.OrbitChip
import dev.okarin.rustygrade.ui.components.OrbitMultilineTextField
import dev.okarin.rustygrade.ui.components.OrbitSlider
import dev.okarin.rustygrade.ui.components.OrbitTextField
import dev.okarin.rustygrade.ui.icons.OrbitIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.screens.Caption
import dev.okarin.rustygrade.ui.screens.NameDialog
import dev.okarin.rustygrade.ui.screens.SettingLabel
import dev.okarin.rustygrade.ui.screens.ToggleRow
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.hud
import dev.okarin.rustygrade.ui.theme.withAlpha
import java.io.ByteArrayOutputStream
import java.nio.charset.StandardCharsets
import java.util.Locale
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.pow
import kotlin.math.round
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.rustygrade_ffi.PeqApoImportDto
import uniffi.rustygrade_ffi.PeqBandDto
import uniffi.rustygrade_ffi.PeqFilterTypeDto
import uniffi.rustygrade_ffi.peqEffectivePreampDb
import uniffi.rustygrade_ffi.peqParseApo
import uniffi.rustygrade_ffi.peqResponseCurve

private const val MAX_PEQ_BANDS = 32
private const val CURVE_POINTS = 96
private const val MIN_FREQ_HZ = 20.0
private const val MAX_FREQ_HZ = 20_000.0
private const val LOG_FREQ_SPAN = 6.907755278982137 // ln(20000 / 20)
private const val MIN_Q = 0.1
private const val MAX_Q = 20.0
private const val LOG_Q_SPAN = 5.298317366548036 // ln(20 / 0.1)
private const val MAX_APO_FILE_BYTES = 256 * 1024

private val GRID_FREQS_HZ = doubleArrayOf(50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0)
private val LABEL_FREQS = listOf(50.0 to "50", 200.0 to "200", 1000.0 to "1k", 5000.0 to "5k", 10_000.0 to "10k")
private val DEFAULT_ADD_FREQS = doubleArrayOf(100.0, 250.0, 1000.0, 4000.0, 8000.0, 60.0, 500.0, 2000.0, 6000.0, 12_000.0)

private fun PeqFilterTypeDto.shortLabel(): String = when (this) {
    PeqFilterTypeDto.PK -> "PK"
    PeqFilterTypeDto.LS -> "LS"
    PeqFilterTypeDto.HS -> "HS"
    PeqFilterTypeDto.LP -> "LP"
    PeqFilterTypeDto.HP -> "HP"
}

private fun PeqFilterTypeDto.usesGain(): Boolean =
    this == PeqFilterTypeDto.PK || this == PeqFilterTypeDto.LS || this == PeqFilterTypeDto.HS

private fun freqFraction(hz: Double): Float =
    (ln(hz.coerceIn(MIN_FREQ_HZ, MAX_FREQ_HZ) / MIN_FREQ_HZ) / LOG_FREQ_SPAN).toFloat().coerceIn(0f, 1f)

private fun sliderToFreq(t: Float): Double {
    val raw = MIN_FREQ_HZ * (MAX_FREQ_HZ / MIN_FREQ_HZ).pow(t.toDouble().coerceIn(0.0, 1.0))
    return when {
        raw < 100.0 -> round(raw)
        raw < 1000.0 -> round(raw)
        raw < 10_000.0 -> round(raw / 10.0) * 10.0
        else -> round(raw / 50.0) * 50.0
    }.coerceIn(MIN_FREQ_HZ, MAX_FREQ_HZ)
}

private fun qFraction(q: Double): Float =
    (ln(q.coerceIn(MIN_Q, MAX_Q) / MIN_Q) / LOG_Q_SPAN).toFloat().coerceIn(0f, 1f)

private fun sliderToQ(t: Float): Double {
    val raw = MIN_Q * (MAX_Q / MIN_Q).pow(t.toDouble().coerceIn(0.0, 1.0))
    return (round(raw * 100.0) / 100.0).coerceIn(MIN_Q, MAX_Q)
}

private fun formatFreq(hz: Double): String = when {
    hz >= 1000.0 -> {
        val khz = hz / 1000.0
        val str = if (abs(khz - round(khz)) < 0.005) {
            khz.roundToInt().toString()
        } else {
            String.format(Locale.US, "%.2f", khz).trimEnd('0').trimEnd('.')
        }
        "$str kHz"
    }
    else -> "${hz.roundToInt()} Hz"
}

/**
 * Logarithmic 20 Hz – 20 kHz parametric EQ frequency-response curve preview.
 * Highlights the selected band's center-frequency marker in gold and scales Y range dynamically.
 */
@Composable
fun PeqCurvePreview(
    bands: List<PeqBandDto>,
    preampDb: Double,
    autoPreamp: Boolean,
    enabled: Boolean,
    modifier: Modifier = Modifier,
    selectedBandIndex: Int = -1,
    showFreqLabels: Boolean = false,
) {
    val curveDb = remember(preampDb, autoPreamp, bands) {
        peqResponseCurve(preampDb, autoPreamp, bands, CURVE_POINTS.toUInt())
    }
    val shape = Orbit.Shapes.card
    val isMaterial = Orbit.IsMaterial
    val bg = if (isMaterial) Orbit.Void else Orbit.Card
    val grid = Orbit.LineSoft
    val zeroLine = Orbit.Line
    val curveColor = if (enabled) Orbit.Teal else Orbit.TextMute
    val mutedDotColor = Orbit.TextMute
    val activeDotColor = Orbit.Gold
    val fillTop = curveColor.withAlpha(if (enabled) 0.24f else 0.08f)
    val fillBottom = curveColor.withAlpha(0f)

    val maxAbs = remember(curveDb, enabled) {
        if (!enabled) 0f else curveDb.maxOfOrNull { abs(it).toFloat() } ?: 0f
    }
    val rangeDb = when {
        maxAbs > 18f -> 24f
        maxAbs > 12f -> 18f
        else -> 12f
    }

    Column(
        modifier
            .fillMaxWidth()
            .clip(shape)
            .background(bg, shape)
            .border(BorderStroke(Dimens.Stroke, grid), shape)
            .padding(horizontal = Space.M, vertical = Space.S),
    ) {
        Box(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .drawWithCache {
                    val w = size.width
                    val h = size.height
                    if (w <= 2f || h <= 2f) return@drawWithCache onDrawBehind {}
                    val midY = h / 2f
                    val halfSpan = h * 0.44f
                    val strokeW = 2.dp.toPx()
                    val hair = Dimens.Stroke.toPx()
                    val n = curveDb.size.coerceAtLeast(2)

                    val pts = Array(n) { i ->
                        val x = w * (i / (n - 1).toFloat())
                        val db = if (enabled) curveDb[i].toFloat().coerceIn(-rangeDb, rangeDb) else 0f
                        val y = midY - (db / rangeDb) * halfSpan
                        Offset(x, y)
                    }
                    val curve = Path().apply {
                        moveTo(pts[0].x, pts[0].y)
                        for (i in 1 until n) {
                            val prev = pts[i - 1]
                            val cur = pts[i]
                            val midX = (prev.x + cur.x) * 0.5f
                            val midPtY = (prev.y + cur.y) * 0.5f
                            quadraticTo(prev.x, prev.y, midX, midPtY)
                        }
                        lineTo(pts.last().x, pts.last().y)
                    }
                    val fill = Path().apply {
                        addPath(curve)
                        lineTo(pts.last().x, midY)
                        lineTo(pts.first().x, midY)
                        close()
                    }
                    val fillBrush = Brush.verticalGradient(listOf(fillTop, fillBottom), startY = 0f, endY = h)

                    val bandMarkers = bands.mapIndexedNotNull { idx, band ->
                        if (!band.enabled && idx != selectedBandIndex) return@mapIndexedNotNull null
                        val fx = freqFraction(band.freqHz)
                        val pos = fx * (n - 1)
                        val lo = pos.toInt().coerceIn(0, n - 1)
                        val hi = (lo + 1).coerceIn(0, n - 1)
                        val frac = pos - lo
                        val y = pts[lo].y + (pts[hi].y - pts[lo].y) * frac
                        Triple(idx == selectedBandIndex, band.enabled, Offset(w * fx, y))
                    }
                    val dotR = 2.5.dp.toPx()
                    val selectedR = 4.dp.toPx()

                    onDrawBehind {
                        clipRect {
                            drawLine(grid, Offset(0f, h * 0.25f), Offset(w, h * 0.25f), strokeWidth = hair)
                            drawLine(zeroLine, Offset(0f, midY), Offset(w, midY), strokeWidth = hair)
                            drawLine(grid, Offset(0f, h * 0.75f), Offset(w, h * 0.75f), strokeWidth = hair)
                            for (gf in GRID_FREQS_HZ) {
                                val gx = w * freqFraction(gf)
                                drawLine(grid.withAlpha(0.55f), Offset(gx, 0f), Offset(gx, h), strokeWidth = hair)
                            }
                            drawPath(fill, fillBrush)
                            drawPath(
                                curve,
                                curveColor,
                                style = Stroke(width = strokeW, cap = StrokeCap.Round, join = StrokeJoin.Round),
                            )
                            for ((isSelected, bandOn, center) in bandMarkers) {
                                val c = when {
                                    isSelected -> activeDotColor
                                    bandOn -> curveColor
                                    else -> mutedDotColor
                                }
                                drawCircle(c, radius = if (isSelected) selectedR else dotR, center = center)
                            }
                        }
                    }
                },
        )
        if (showFreqLabels) {
            Spacer(Modifier.height(Space.Hair))
            FrequencyAxisLabels(Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun FrequencyAxisLabels(modifier: Modifier = Modifier) {
    Layout(
        content = {
            LABEL_FREQS.forEach { (_, text) ->
                Text(text, color = Orbit.TextMute, style = OrbitType.MicroBadge, maxLines = 1)
            }
        },
        modifier = modifier,
    ) { measurables, constraints ->
        val placeables = measurables.map { it.measure(constraints.copy(minWidth = 0)) }
        val h = placeables.maxOfOrNull { it.height } ?: 0
        val w = constraints.maxWidth
        layout(w, h) {
            placeables.forEachIndexed { idx, p ->
                val frac = freqFraction(LABEL_FREQS[idx].first)
                val x = (w * frac - p.width / 2f).roundToInt().coerceIn(0, (w - p.width).coerceAtLeast(0))
                p.placeRelative(x, 0)
            }
        }
    }
}

/**
 * Compact Parametric EQ controls shown in the player's sound sheet: master toggle,
 * live frequency-response curve, saved profile switcher chips, and button to open the full editor.
 */
@Composable
fun PeqQuickControls(onOpenFullEditor: (() -> Unit)? = null) {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val usb by PlaybackHub.usb.collectAsStateWithLifecycle()
    val s = settings ?: return
    val bitPerfectActive = usb is UsbStatus.Active
    val active = s.peqEnabled && !bitPerfectActive
    val effPreamp = remember(s.peqPreampDb, s.peqAutoPreamp, s.peqBands) {
        peqEffectivePreampDb(s.peqPreampDb, s.peqAutoPreamp, s.peqBands)
    }
    val profileDisplay = if (s.peqActiveProfile.isNotBlank()) {
        s.peqActiveProfile
    } else {
        hud(if (s.peqBands.isEmpty()) "FLAT" else "CUSTOM")
    }

    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
        ToggleRow(
            "PARAMETRIC EQ",
            s.peqEnabled,
            { env.library.setPeq(it, s.peqPreampDb, s.peqAutoPreamp, s.peqActiveProfile, s.peqBands) },
            caption = if (bitPerfectActive) "Bypassed during Direct USB bit-perfect playback." else null,
        )
        PeqCurvePreview(
            bands = s.peqBands,
            preampDb = s.peqPreampDb,
            autoPreamp = s.peqAutoPreamp,
            enabled = active,
            modifier = Modifier.height(76.dp),
        )
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Space.S),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "$profileDisplay · ${s.peqBands.size} ${hud(if (s.peqBands.size == 1) "BAND" else "BANDS")}",
                color = if (active) Orbit.Teal else Orbit.TextDim,
                style = OrbitType.Hud,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                String.format(Locale.US, "%s %+.1f dB", hud("PREAMP"), effPreamp),
                color = if (effPreamp < -0.05) Orbit.Gold else Orbit.TextDim,
                style = OrbitType.Numeric,
                maxLines = 1,
                softWrap = false,
            )
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
            OrbitChip(
                label = "FLAT",
                active = s.peqEnabled && s.peqActiveProfile.isBlank() && s.peqBands.isEmpty(),
                onClick = { env.library.setPeq(true, 0.0, s.peqAutoPreamp, "", emptyList()) },
            )
            s.peqProfiles.forEach { profile ->
                OrbitChip(
                    label = profile.name,
                    active = s.peqEnabled && s.peqActiveProfile.equals(profile.name, ignoreCase = true),
                    onClick = {
                        env.library.setPeq(true, profile.preampDb, false, profile.name, profile.bands)
                    },
                )
            }
        }
        if (onOpenFullEditor != null) {
            OrbitButton(
                "OPEN PARAMETRIC EQ",
                onClick = onOpenFullEditor,
                modifier = Modifier.fillMaxWidth(),
                icon = OrbitIcons.Sliders,
            )
        }
    }
}

/** Full Parametric EQ editor in Settings → Equalizer. */
@Composable
fun ParametricEqEditor() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val usb by PlaybackHub.usb.collectAsStateWithLifecycle()
    val s = settings ?: return
    val bitPerfectActive = usb is UsbStatus.Active

    var isDragging by remember { mutableStateOf(false) }
    var lastLiveCommitMs by remember { mutableLongStateOf(0L) }
    var draftBands by remember { mutableStateOf(s.peqBands) }
    var draftPreamp by remember { mutableDoubleStateOf(s.peqPreampDb) }
    var draftAutoPreamp by remember { mutableStateOf(s.peqAutoPreamp) }
    var draftProfile by remember { mutableStateOf(s.peqActiveProfile) }
    LaunchedEffect(s.peqBands, s.peqPreampDb, s.peqAutoPreamp, s.peqActiveProfile) {
        if (!isDragging) {
            draftBands = s.peqBands
            draftPreamp = s.peqPreampDb
            draftAutoPreamp = s.peqAutoPreamp
            draftProfile = s.peqActiveProfile
        }
    }
    var expandedBand by rememberSaveable { mutableIntStateOf(-1) }
    var showImport by remember { mutableStateOf(false) }
    var showSaveProfile by remember { mutableStateOf(false) }
    var profileToDelete by remember { mutableStateOf<String?>(null) }
    var importNotice by remember { mutableStateOf<String?>(null) }

    val active = s.peqEnabled && !bitPerfectActive
    val effPreamp = remember(draftPreamp, draftAutoPreamp, draftBands) {
        peqEffectivePreampDb(draftPreamp, draftAutoPreamp, draftBands)
    }

    fun commit(
        enabled: Boolean = s.peqEnabled,
        preamp: Double = draftPreamp,
        autoPreamp: Boolean = draftAutoPreamp,
        profile: String = draftProfile,
        bands: List<PeqBandDto> = draftBands,
    ) {
        env.library.setPeq(enabled, preamp, autoPreamp, profile, bands)
    }

    fun commitThrottled(
        preamp: Double = draftPreamp,
        profile: String = draftProfile,
        bands: List<PeqBandDto> = draftBands,
    ) {
        val now = SystemClock.elapsedRealtime()
        if (now - lastLiveCommitMs >= 100L) {
            lastLiveCommitMs = now
            commit(preamp = preamp, profile = profile, bands = bands)
        }
    }

    val activeSavedProfile = s.peqProfiles.firstOrNull { it.name.equals(draftProfile, ignoreCase = true) }
    val profileDisplay = if (draftProfile.isNotBlank()) {
        draftProfile
    } else {
        hud(if (draftBands.isEmpty()) "FLAT" else "CUSTOM")
    }

    Column(verticalArrangement = Arrangement.spacedBy(Space.M)) {
        ToggleRow(
            "PARAMETRIC EQ",
            s.peqEnabled,
            { commit(enabled = it) },
            caption = if (bitPerfectActive) {
                "Bypassed while Direct USB bit-perfect output is active."
            } else {
                "Biquad filters (PK/LS/HS/LP/HP) with AutoEQ / APO import."
            },
        )
        PeqCurvePreview(
            bands = draftBands,
            preampDb = draftPreamp,
            autoPreamp = draftAutoPreamp,
            enabled = active,
            selectedBandIndex = expandedBand,
            showFreqLabels = true,
            modifier = Modifier.height(148.dp),
        )
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(Space.S),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "${hud("PROFILE")}: $profileDisplay",
                color = if (active) Orbit.Teal else Orbit.TextDim,
                style = OrbitType.Hud,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                String.format(Locale.US, "%s %+.1f dB", hud("PREAMP"), effPreamp),
                color = if (effPreamp < -0.05) Orbit.Gold else Orbit.TextDim,
                style = OrbitType.Numeric,
                maxLines = 1,
                softWrap = false,
            )
        }
        ToggleRow(
            "AUTO PREAMP",
            draftAutoPreamp,
            { on ->
                draftAutoPreamp = on
                commit(autoPreamp = on)
            },
            caption = "Automatically prevent clipping from overlapping boosts.",
        )
        if (!draftAutoPreamp) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingLabel("PREAMP", Modifier.weight(1f))
                    Text(
                        String.format(Locale.US, "%+.1f dB", draftPreamp),
                        color = if (draftPreamp < -0.05) Orbit.Gold else Orbit.TextDim,
                        style = OrbitType.Numeric,
                    )
                }
                OrbitSlider(
                    value = draftPreamp.toFloat(),
                    valueRange = -24f..12f,
                    accent = if (active) Orbit.Teal else Orbit.TextMute,
                    contentDescription = "Manual preamp gain",
                    onValueChange = { raw ->
                        isDragging = true
                        val next = (round(raw * 10.0) / 10.0).coerceIn(-24.0, 12.0)
                        draftPreamp = next
                        draftProfile = ""
                        commitThrottled(preamp = next, profile = "")
                    },
                    onValueChangeFinished = {
                        isDragging = false
                        lastLiveCommitMs = SystemClock.elapsedRealtime()
                        commit(preamp = draftPreamp, profile = "")
                    },
                )
            }
        }
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.Xs),
        ) {
            Row(
                Modifier.weight(1f).horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(Space.Compact),
            ) {
                OrbitChip(
                    label = "FLAT",
                    active = draftProfile.isBlank() && draftBands.isEmpty(),
                    onClick = {
                        expandedBand = -1
                        draftBands = emptyList()
                        draftPreamp = 0.0
                        draftProfile = ""
                        commit(preamp = 0.0, profile = "", bands = emptyList())
                    },
                )
                s.peqProfiles.forEach { profile ->
                    OrbitChip(
                        label = profile.name,
                        active = draftProfile.equals(profile.name, ignoreCase = true),
                        onClick = {
                            expandedBand = -1
                            draftBands = profile.bands
                            draftPreamp = profile.preampDb
                            draftAutoPreamp = false
                            draftProfile = profile.name
                            commit(
                                enabled = true,
                                preamp = profile.preampDb,
                                autoPreamp = false,
                                profile = profile.name,
                                bands = profile.bands,
                            )
                        },
                    )
                }
            }
            if (activeSavedProfile != null) {
                IconTap(
                    OrbitIcons.Trash,
                    "Delete saved profile",
                    Orbit.Danger,
                    iconSize = Dimens.IconS,
                ) {
                    profileToDelete = activeSavedProfile.name
                }
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
            OrbitButton(
                "IMPORT APO",
                onClick = { showImport = true },
                modifier = Modifier.weight(1f),
                icon = OrbitIcons.Upload,
            )
            OrbitButton(
                "SAVE PROFILE",
                onClick = { showSaveProfile = true },
                modifier = Modifier.weight(1f),
                icon = OrbitIcons.Plus,
            )
        }
        importNotice?.let { msg ->
            Caption(hud(msg), color = Orbit.Teal)
        }
        Divider()
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            SettingLabel("BANDS (${draftBands.size}/$MAX_PEQ_BANDS)", Modifier.weight(1f))
            OrbitButton(
                "ADD BAND",
                onClick = {
                    if (draftBands.size < MAX_PEQ_BANDS) {
                        val freq = DEFAULT_ADD_FREQS[draftBands.size % DEFAULT_ADD_FREQS.size]
                        val updated = draftBands + PeqBandDto(
                            enabled = true,
                            filterType = PeqFilterTypeDto.PK,
                            freqHz = freq,
                            gainDb = 0.0,
                            q = 1.0,
                        )
                        draftBands = updated
                        draftProfile = ""
                        expandedBand = updated.lastIndex
                        commit(profile = "", bands = updated)
                    }
                },
                icon = OrbitIcons.Plus,
                enabled = draftBands.size < MAX_PEQ_BANDS,
            )
        }
        if (draftBands.isEmpty()) {
            Caption("No bands configured. Add a band or import an Equalizer APO / AutoEQ .txt file.")
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                draftBands.forEachIndexed { index, band ->
                    PeqBandCard(
                        band = band,
                        expanded = expandedBand == index,
                        active = active,
                        onToggleExpand = {
                            expandedBand = if (expandedBand == index) -1 else index
                        },
                        onToggleEnabled = {
                            val updated = draftBands.toMutableList()
                            updated[index] = band.copy(enabled = !band.enabled)
                            draftBands = updated
                            draftProfile = ""
                            commit(profile = "", bands = updated)
                        },
                        onChangeDraft = { newBand ->
                            if (index !in draftBands.indices) return@PeqBandCard
                            isDragging = true
                            val updated = draftBands.toMutableList()
                            updated[index] = newBand
                            draftBands = updated
                            draftProfile = ""
                            commitThrottled(profile = "", bands = updated)
                        },
                        onCommit = {
                            isDragging = false
                            lastLiveCommitMs = SystemClock.elapsedRealtime()
                            commit(profile = "", bands = draftBands)
                        },
                        onCommitBand = { newBand ->
                            val updated = draftBands.toMutableList()
                            updated[index] = newBand
                            draftBands = updated
                            draftProfile = ""
                            commit(profile = "", bands = updated)
                        },
                        onDelete = {
                            val updated = draftBands.toMutableList().apply { removeAt(index) }
                            draftBands = updated
                            draftProfile = ""
                            if (expandedBand == index) expandedBand = -1
                            else if (expandedBand > index) expandedBand -= 1
                            commit(profile = "", bands = updated)
                        },
                    )
                }
            }
        }
        OrbitButton(
            "RESET FLAT",
            onClick = {
                expandedBand = -1
                importNotice = null
                draftBands = emptyList()
                draftPreamp = 0.0
                draftAutoPreamp = true
                draftProfile = ""
                commit(preamp = 0.0, autoPreamp = true, profile = "", bands = emptyList())
            },
            modifier = Modifier.fillMaxWidth(),
            icon = OrbitIcons.Refresh,
        )
    }

    if (showImport) {
        PeqImportSheet(
            onImport = { profileName, parsed ->
                showImport = false
                val hasPreamp = parsed.preampDb != null
                val auto = !hasPreamp
                val preamp = parsed.preampDb ?: 0.0
                val cleanName = profileName?.trim().orEmpty()
                val eff = peqEffectivePreampDb(preamp, auto, parsed.bands)
                expandedBand = -1
                draftBands = parsed.bands
                draftPreamp = preamp
                draftAutoPreamp = auto
                draftProfile = cleanName
                val skipped = if (parsed.skippedLines > 0u) " · ${parsed.skippedLines} SKIPPED" else ""
                importNotice = String.format(
                    Locale.US,
                    "IMPORTED %d BANDS · PREAMP %+.1f dB%s",
                    parsed.bands.size,
                    eff,
                    skipped,
                )
                if (cleanName.isNotEmpty()) {
                    env.library.saveAndApplyPeqProfile(
                        name = cleanName,
                        profilePreampDb = eff,
                        enabled = true,
                        activePreampDb = preamp,
                        autoPreamp = auto,
                        bands = parsed.bands,
                    )
                } else {
                    env.library.setPeq(true, preamp, auto, "", parsed.bands)
                }
            },
            onDismiss = { showImport = false },
        )
    }

    if (showSaveProfile) {
        NameDialog(
            title = "SAVE PEQ PROFILE",
            initial = draftProfile,
            confirmLabel = "SAVE",
            placeholder = "PROFILE NAME",
            onConfirm = { name ->
                showSaveProfile = false
                val savedPreamp = effPreamp
                val savedBands = draftBands
                val prevProfile = draftProfile
                val prevPreamp = draftPreamp
                val prevAuto = draftAutoPreamp
                draftProfile = name
                draftAutoPreamp = false
                draftPreamp = savedPreamp
                env.library.saveAndApplyPeqProfile(
                    name = name,
                    profilePreampDb = savedPreamp,
                    enabled = s.peqEnabled,
                    activePreampDb = savedPreamp,
                    autoPreamp = false,
                    bands = savedBands,
                    onError = {
                        draftProfile = prevProfile
                        draftPreamp = prevPreamp
                        draftAutoPreamp = prevAuto
                    },
                )
            },
            onDismiss = { showSaveProfile = false },
        )
    }

    profileToDelete?.let { name ->
        ConfirmDialog(
            message = if (Orbit.IsMaterial) {
                "Delete saved PEQ profile \"$name\"?"
            } else {
                "DELETE SAVED PEQ PROFILE \"$name\"?"
            },
            confirmLabel = "DELETE",
            onConfirm = {
                profileToDelete = null
                if (draftProfile.equals(name, ignoreCase = true)) draftProfile = ""
                env.library.deletePeqProfile(name)
            },
            onDismiss = { profileToDelete = null },
        )
    }
}

@Composable
private fun PeqBandCard(
    band: PeqBandDto,
    expanded: Boolean,
    active: Boolean,
    onToggleExpand: () -> Unit,
    onToggleEnabled: () -> Unit,
    onChangeDraft: (PeqBandDto) -> Unit,
    onCommit: () -> Unit,
    onCommitBand: (PeqBandDto) -> Unit,
    onDelete: () -> Unit,
) {
    val shape = Orbit.Shapes.row
    val borderColor = if (expanded) Orbit.Gold else Orbit.LineSoft
    val rowBg = if (Orbit.IsMaterial) Orbit.Void else Orbit.PanelDeep
    val usesGain = band.filterType.usesGain()
    val effectiveActive = active && band.enabled
    val gainText = if (!usesGain) "—" else String.format(Locale.US, "%+.1f dB", band.gainDb)
    val qText = String.format(Locale.US, "Q %.2f", band.q)

    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(rowBg, shape)
            .border(BorderStroke(Dimens.Stroke, borderColor), shape),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = Dimens.Touch)
                .clickable(onClick = onToggleExpand)
                .padding(horizontal = Space.Hair),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.Xs),
        ) {
            Box(
                Modifier
                    .size(Dimens.Touch)
                    .clip(Orbit.Shapes.icon)
                    .semantics {
                        contentDescription = if (band.enabled) {
                            "Disable band ${band.filterType.shortLabel()} ${formatFreq(band.freqHz)}"
                        } else {
                            "Enable band ${band.filterType.shortLabel()} ${formatFreq(band.freqHz)}"
                        }
                        role = Role.Switch
                    }
                    .pressable(pressedScale = 0.9f, onClick = onToggleEnabled),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(if (band.enabled) Orbit.Teal else Orbit.TextMute),
                )
            }
            Text(
                band.filterType.shortLabel(),
                color = if (band.enabled) Orbit.Gold else Orbit.TextMute,
                style = OrbitType.Badge,
                modifier = Modifier.widthIn(min = 24.dp),
            )
            Text(
                formatFreq(band.freqHz),
                color = if (band.enabled) Orbit.Text else Orbit.TextMute,
                style = OrbitType.Numeric,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                gainText,
                color = when {
                    !band.enabled || !usesGain -> Orbit.TextMute
                    abs(band.gainDb) > 0.05 -> Orbit.Teal
                    else -> Orbit.TextDim
                },
                style = OrbitType.Numeric,
                textAlign = TextAlign.End,
                modifier = Modifier.widthIn(min = 52.dp),
            )
            Text(
                qText,
                color = Orbit.TextDim,
                style = OrbitType.Numeric,
                textAlign = TextAlign.End,
                modifier = Modifier.widthIn(min = 42.dp),
            )
            Icon(
                OrbitIcons.Chevrondown,
                if (expanded) "Collapse band" else "Expand band",
                tint = Orbit.TextDim,
                modifier = Modifier
                    .size(Dimens.IconS)
                    .graphicsLayer { rotationZ = if (expanded) 180f else 0f },
            )
            IconTap(OrbitIcons.X, "Delete band", Orbit.TextDim, iconSize = Dimens.IconS, onClick = onDelete)
        }
        if (expanded) {
            Divider()
            Column(
                Modifier.padding(horizontal = Space.M, vertical = Space.S),
                verticalArrangement = Arrangement.spacedBy(Space.S),
            ) {
                Row(
                    Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(Space.Compact),
                ) {
                    PeqFilterTypeDto.entries.forEach { ft ->
                        OrbitChip(
                            label = ft.shortLabel(),
                            active = band.filterType == ft,
                            onClick = {
                                val nextGain = if (ft.usesGain()) band.gainDb else 0.0
                                onCommitBand(band.copy(filterType = ft, gainDb = nextGain))
                            },
                        )
                    }
                }
                Column(verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        SettingLabel("FREQ", Modifier.weight(1f))
                        Text(formatFreq(band.freqHz), color = Orbit.Text, style = OrbitType.Numeric)
                    }
                    OrbitSlider(
                        value = freqFraction(band.freqHz),
                        valueRange = 0f..1f,
                        accent = if (effectiveActive) Orbit.Teal else Orbit.TextMute,
                        contentDescription = "Band frequency",
                        onValueChange = { onChangeDraft(band.copy(freqHz = sliderToFreq(it))) },
                        onValueChangeFinished = onCommit,
                    )
                }
                if (usesGain) {
                    Column(verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            SettingLabel("GAIN", Modifier.weight(1f))
                            Text(
                                String.format(Locale.US, "%+.1f dB", band.gainDb),
                                color = if (abs(band.gainDb) > 0.05) Orbit.Teal else Orbit.TextDim,
                                style = OrbitType.Numeric,
                            )
                        }
                        OrbitSlider(
                            value = band.gainDb.toFloat(),
                            valueRange = -24f..24f,
                            accent = if (effectiveActive) Orbit.Teal else Orbit.TextMute,
                            contentDescription = "Band gain",
                            onValueChange = { raw ->
                                val g = (round(raw * 10.0) / 10.0).coerceIn(-24.0, 24.0)
                                onChangeDraft(band.copy(gainDb = g))
                            },
                            onValueChangeFinished = onCommit,
                        )
                    }
                }
                Column(verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        SettingLabel("Q", Modifier.weight(1f))
                        Text(String.format(Locale.US, "%.2f", band.q), color = Orbit.Text, style = OrbitType.Numeric)
                    }
                    OrbitSlider(
                        value = qFraction(band.q),
                        valueRange = 0f..1f,
                        accent = if (effectiveActive) Orbit.Teal else Orbit.TextMute,
                        contentDescription = "Band Q factor",
                        onValueChange = { onChangeDraft(band.copy(q = sliderToQ(it))) },
                        onValueChangeFinished = onCommit,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PeqImportSheet(
    onImport: (profileName: String?, parsed: PeqApoImportDto) -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var profileName by rememberSaveable { mutableStateOf("") }
    var pastedText by rememberSaveable { mutableStateOf("") }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    val fileLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val loaded = withContext(Dispatchers.IO) {
                runCatching {
                    val text = readBoundedUtf8(context, uri)
                    val parsed = peqParseApo(text)
                    val suggested = deriveProfileName(context, uri)
                    suggested to parsed
                }
            }
            loaded
                .onSuccess { (suggested, parsed) ->
                    val chosen = profileName.trim().ifEmpty { suggested.orEmpty() }.ifEmpty { null }
                    onImport(chosen, parsed)
                }
                .onFailure { e ->
                    errorMsg = e.message ?: "Could not parse APO file"
                }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberBottomSheetState(
            initialValue = SheetValue.Hidden,
            enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded),
        ),
        shape = Orbit.Shapes.sheet,
        containerColor = Orbit.PanelDeep,
        contentColor = Orbit.Text,
        dragHandle = { BottomSheetDefaults.DragHandle(color = Orbit.Line) },
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = Space.Gutter)
                .padding(bottom = Space.Xl),
            verticalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            Kicker("IMPORT APO / AUTOEQ")
            Caption("Import an Equalizer APO or AutoEQ .txt preset, or paste its filter lines below.")
            OrbitButton(
                "IMPORT .TXT FILE",
                onClick = {
                    errorMsg = null
                    fileLauncher.launch(arrayOf("text/*", "*/*"))
                },
                modifier = Modifier.fillMaxWidth(),
                icon = OrbitIcons.Upload,
                primary = true,
            )
            Divider()
            SettingLabel("PASTE APO TEXT")
            OrbitTextField(
                value = profileName,
                onValueChange = { profileName = it },
                modifier = Modifier.fillMaxWidth(),
                placeholder = "PROFILE NAME (OPTIONAL)",
            )
            OrbitMultilineTextField(
                value = pastedText,
                onValueChange = {
                    pastedText = it
                    errorMsg = null
                },
                modifier = Modifier.fillMaxWidth(),
                placeholder = "Preamp: -6.2 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.4 dB Q 0.71",
            )
            errorMsg?.let { err ->
                Caption(err, color = Orbit.Danger)
            }
            OrbitButton(
                "APPLY",
                onClick = {
                    runCatching { peqParseApo(pastedText) }
                        .onSuccess { parsed ->
                            val chosen = profileName.trim().ifEmpty { null }
                            onImport(chosen, parsed)
                        }
                        .onFailure { e ->
                            errorMsg = e.message ?: "Invalid APO configuration"
                        }
                },
                modifier = Modifier.fillMaxWidth(),
                icon = OrbitIcons.Check,
                primary = true,
                enabled = pastedText.isNotBlank(),
            )
        }
    }
}

private fun readBoundedUtf8(context: Context, uri: Uri): String {
    val stream = context.contentResolver.openInputStream(uri) ?: error("Could not open the selected file")
    return stream.use { input ->
        val out = ByteArrayOutputStream()
        val buf = ByteArray(8 * 1024)
        var total = 0
        while (true) {
            val n = input.read(buf)
            if (n <= 0) break
            total += n
            if (total > MAX_APO_FILE_BYTES) error("File exceeds 256 KB limit")
            out.write(buf, 0, n)
        }
        String(out.toByteArray(), StandardCharsets.UTF_8)
    }
}

private fun deriveProfileName(context: Context, uri: Uri): String? {
    val raw = runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (idx >= 0 && cursor.moveToFirst()) cursor.getString(idx) else null
        }
    }.getOrNull()?.takeIf { it.isNotBlank() }
        ?: uri.lastPathSegment?.substringAfterLast('/')?.takeIf { it.isNotBlank() }
        ?: return null
    val trimmed = raw.trim()
    val stripped = when {
        trimmed.endsWith(".txt", ignoreCase = true) -> trimmed.dropLast(4)
        trimmed.endsWith(".apo", ignoreCase = true) -> trimmed.dropLast(4)
        else -> trimmed
    }.trim()
    return stripped.takeIf { it.isNotEmpty() }
}
