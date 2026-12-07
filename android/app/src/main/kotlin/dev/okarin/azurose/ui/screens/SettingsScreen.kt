package dev.okarin.azurose.ui.screens

import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import kotlinx.coroutines.delay
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.azurose.FetchUi
import dev.okarin.azurose.R
import dev.okarin.azurose.ScanUi
import dev.okarin.azurose.ui.AudioOutputSettings
import dev.okarin.azurose.ui.LocalEnv
import dev.okarin.azurose.ui.ParametricEqEditor
import dev.okarin.azurose.ui.components.AppButton
import dev.okarin.azurose.ui.components.AppChip
import dev.okarin.azurose.ui.components.AppDivider
import dev.okarin.azurose.ui.components.AppTextField
import dev.okarin.azurose.ui.components.IconTap
import dev.okarin.azurose.ui.components.ScreenHeader
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.theme.AppColors
import dev.okarin.azurose.ui.nav.Tab
import dev.okarin.azurose.ui.theme.AppRadii
import dev.okarin.azurose.ui.theme.AppType
import dev.okarin.azurose.ui.theme.ColorSchemes
import dev.okarin.azurose.ui.theme.Dimens
import dev.okarin.azurose.ui.theme.Space
import uniffi.azurose_ffi.ArtistPictureSettingsInput

/** Settings tab: library sources and scan, appearance, audio, system and about panels. */
@Composable
fun SettingsScreen() {
    val env = LocalEnv.current
    val context = LocalContext.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val scan by env.library.scan.collectAsStateWithLifecycle()
    val appVersion = remember { appVersionName(context) }

    val status = "v$appVersion"
    val section = env.nav.settingsSection

    Column(Modifier.fillMaxSize()) {
        ScreenHeader("Settings", status = status)
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = Space.Gutter, vertical = Space.Xs),
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            AppChip("General", active = section == 0, onClick = { env.nav.settingsSection = 0 })
            AppChip("Equalizer", active = section == 1, onClick = { env.nav.settingsSection = 1 })
        }
        if (section == 1) {
            Column(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = Space.Gutter, vertical = Space.S),
                verticalArrangement = Arrangement.spacedBy(Space.Xxl),
            ) {
                SettingsPanel("Parametric EQ") {
                    ParametricEqEditor()
                }
                Spacer(Modifier.height(Space.S))
            }
            return@Column
        }
        Column(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Space.Gutter, vertical = Space.S),
            verticalArrangement = Arrangement.spacedBy(Space.Xxl),
        ) {
            SettingsPanel("Library") {
                val s = settings
                if (s != null) {
                    ToggleRow(
                        "MediaStore",
                        s.useMediaStore,
                        { env.library.setUseMediaStore(it) },
                        caption = "Index device audio.",
                    )
                    ToggleRow(
                        "Scan on startup",
                        s.scanOnStartup,
                        { env.library.setScanOnStartup(it) },
                        caption = "Scan library on launch.",
                    )
                    if (s.safTrees.isEmpty()) {
                        Caption("No folders added")
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(Space.Xs)) {
                            s.safTrees.forEach { uri ->
                                FolderRow(folderName(uri), onRemove = { env.library.removeTreeAndRescan(uri) })
                            }
                        }
                    }
                    AppDivider()
                }

                val running = scan is ScanUi.Running
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
                    AppButton("Add folder", onClick = { env.addFolder() }, modifier = Modifier.weight(1f), icon = AppIcons.CreateNewFolder)
                    if (running) {
                        AppButton("Cancel", onClick = { env.library.cancelScan() }, modifier = Modifier.weight(1f), danger = true)
                    } else {
                        AppButton("Rescan", onClick = { env.scan() }, modifier = Modifier.weight(1f), primary = true)
                    }
                }
                ScanStatus(scan)
            }

            SettingsPanel("Appearance") {
                val s = settings
                if (s != null) {
                    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                        SettingLabel("Color scheme")
                        Row(horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
                            listOf(
                                ColorSchemes.SYSTEM to "System",
                                ColorSchemes.DARK to "Dark",
                                ColorSchemes.LIGHT to "Light",
                            ).forEach { (key, label) ->
                                AppChip(
                                    label,
                                    active = s.colorScheme == key,
                                    onClick = { env.library.setColorScheme(key) },
                                )
                            }
                        }
                        Caption("Follows Android or forces dark or light.")
                    }
                    AppDivider()
                    ToggleRow(
                        "Dynamic cover accent",
                        s.accentFromCover,
                        { env.library.setAccentFromCover(it) },
                        caption = "Tint the UI from the playing cover.",
                    )
                }
            }

            SettingsPanel("Listening history") {
                val s = settings
                if (s != null) {
                    ToggleRow(
                        "Track listening history",
                        s.listeningStats,
                        { env.library.setListeningStats(it) },
                        caption = "Record what you play for Stats and recaps. Stored only on this device.",
                    )
                    if (s.listeningStats) {
                        ToggleRow(
                            "Show recaps",
                            s.recapPopups,
                            { env.library.setRecapPopups(it) },
                            caption = "Offer a recap when a month or year ends.",
                        )
                        AppButton(
                            "Open Stats",
                            onClick = { env.nav.selectTab(Tab.Stats) },
                            modifier = Modifier.fillMaxWidth(),
                            icon = AppIcons.BarChart,
                        )
                    }
                }
            }

            SettingsPanel("Audio") {
                AudioOutputSettings(onOpenEqualizer = { env.nav.settingsSection = 1 })
            }

            ReplayGainPanel()

            ArtworkSourcesPanel()

            LyricsProvidersPanel()

            ArtistPicturesPanel()

            SettingsPanel("System") {
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.M),
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                        SettingLabel("Battery optimization")
                        Caption("Exempt the app if background playback stops.")
                    }
                    AppButton("Open", onClick = { openBatterySettings(context) })
                }
            }

            SettingsPanel("About") {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.S),
                ) {
                    Image(
                        painter = painterResource(R.drawable.ic_logo),
                        contentDescription = null,
                        modifier = Modifier.size(28.dp),
                    )
                    Text(
                        buildAnnotatedString {
                            withStyle(SpanStyle(color = AppColors.Text, fontWeight = FontWeight.Medium)) {
                                append("Azurose")
                            }
                            withStyle(SpanStyle(color = AppColors.TextMute)) {
                                append(" · ")
                            }
                            withStyle(SpanStyle(color = AppColors.Primary)) {
                                append("v$appVersion")
                            }
                        },
                        style = AppType.Body,
                    )
                }
            }
            Spacer(Modifier.height(Space.S))
        }
    }
}

/** EBU R128 ReplayGain: the auto-analyze toggle and the manual scans live together. */
@Composable
private fun ReplayGainPanel() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val scan by env.library.scan.collectAsStateWithLifecycle()
    val fetchUi by env.library.fetchUi.collectAsStateWithLifecycle()
    val library by env.library.library.collectAsStateWithLifecycle()
    val runningFetch = fetchUi as? FetchUi.Running
    val canStart = runningFetch == null && scan !is ScanUi.Running && (library?.trackCount ?: 0u) > 0u
    val s = settings

    SettingsPanel("ReplayGain") {
        Caption("EBU R128 loudness for consistent album and track levels.")
        if (s != null) {
            ToggleRow(
                "Auto-scan ReplayGain",
                s.autoReplayGain,
                { env.library.setAutoReplayGain(it) },
                caption = "Analyze newly added tracks in the background.",
            )
            AppDivider()
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
            AppButton(
                "Scan ReplayGain",
                onClick = { env.library.scanReplayGain(forceAll = false) },
                modifier = Modifier.weight(1f),
                icon = AppIcons.Tune,
                primary = true,
                enabled = canStart,
            )
            if (runningFetch?.kind.equals("ReplayGain", ignoreCase = true)) {
                AppButton(
                    "Cancel",
                    onClick = { env.library.cancelFetch() },
                    modifier = Modifier.weight(1f),
                    danger = true,
                )
            } else {
                AppButton(
                    "Rescan all",
                    onClick = { env.library.scanReplayGain(forceAll = true) },
                    modifier = Modifier.weight(1f),
                    icon = AppIcons.Refresh,
                    enabled = canStart,
                )
            }
        }
        FetchStatusLine("ReplayGain")
    }
}

/** Cover providers and the batch cover fetch / resync actions. */
@Composable
private fun ArtworkSourcesPanel() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val scan by env.library.scan.collectAsStateWithLifecycle()
    val fetchUi by env.library.fetchUi.collectAsStateWithLifecycle()
    val library by env.library.library.collectAsStateWithLifecycle()
    val runningFetch = fetchUi as? FetchUi.Running
    val canStart = runningFetch == null && scan !is ScanUi.Running && (library?.trackCount ?: 0u) > 0u

    SettingsPanel("Online artwork") {
        Caption("Services asked in order for missing covers.")
        settings?.let { s ->
            Row(horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
                AppChip("iTunes", s.artworkItunes, {
                    env.library.setArtworkSources(!s.artworkItunes, s.artworkDeezer, s.artworkMusicbrainz)
                })
                AppChip("Deezer", s.artworkDeezer, {
                    env.library.setArtworkSources(s.artworkItunes, !s.artworkDeezer, s.artworkMusicbrainz)
                })
                AppChip("MusicBrainz", s.artworkMusicbrainz, {
                    env.library.setArtworkSources(s.artworkItunes, s.artworkDeezer, !s.artworkMusicbrainz)
                })
            }
            AppDivider()
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
            AppButton(
                "Fetch covers",
                onClick = { env.library.fetchMissingCovers() },
                modifier = Modifier.weight(1f),
                icon = AppIcons.Image,
                enabled = canStart,
            )
            AppButton(
                "Resync covers",
                onClick = { env.library.resyncCovers() },
                modifier = Modifier.weight(1f),
                icon = AppIcons.Refresh,
                enabled = canStart,
            )
        }
        FetchStatusLine("Covers")
    }
}

/** Persisted online lyrics provider toggles; Fetch lyrics sits right beside them. */
@Composable
private fun LyricsProvidersPanel() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val scan by env.library.scan.collectAsStateWithLifecycle()
    val fetchUi by env.library.fetchUi.collectAsStateWithLifecycle()
    val library by env.library.library.collectAsStateWithLifecycle()
    val runningFetch = fetchUi as? FetchUi.Running
    val canStart = runningFetch == null && scan !is ScanUi.Running && (library?.trackCount ?: 0u) > 0u
    val s = settings ?: return

    SettingsPanel("Lyrics providers") {
        Caption("Online providers searched for missing lyrics. Disabled providers are never queried.")
        ToggleRow(
            "LRCLIB",
            s.lyricsLrclib,
            { env.library.setLyricsProviders(!s.lyricsLrclib, s.lyricsNetease, s.lyricsKugou, s.lyricsOvh) },
            caption = "Synced LRC, no key required.",
        )
        ToggleRow(
            "NetEase",
            s.lyricsNetease,
            { env.library.setLyricsProviders(s.lyricsLrclib, !s.lyricsNetease, s.lyricsKugou, s.lyricsOvh) },
            caption = "Strong CJK catalogue.",
        )
        ToggleRow(
            "KuGou",
            s.lyricsKugou,
            { env.library.setLyricsProviders(s.lyricsLrclib, s.lyricsNetease, !s.lyricsKugou, s.lyricsOvh) },
            caption = "Chinese catalogue and synced lyrics.",
        )
        ToggleRow(
            "Lyrics.ovh",
            s.lyricsOvh,
            { env.library.setLyricsProviders(s.lyricsLrclib, s.lyricsNetease, s.lyricsKugou, !s.lyricsOvh) },
            caption = "Plain fallback.",
        )
        if (!(s.lyricsLrclib || s.lyricsNetease || s.lyricsKugou || s.lyricsOvh)) {
            Caption("All providers are off: online lyrics are unavailable.", color = AppColors.Warm)
        }
        AppDivider()
        AppButton(
            "Fetch lyrics",
            onClick = { env.library.fetchMissingLyrics() },
            modifier = Modifier.fillMaxWidth(),
            icon = AppIcons.Download,
            primary = true,
            enabled = canStart,
        )
        FetchStatusLine("Lyrics")
    }
}

/** One line of fetch progress / result, shown only in the panel that owns that kind. */
@Composable
private fun FetchStatusLine(kind: String) {
    val env = LocalEnv.current
    val fetchUi by env.library.fetchUi.collectAsStateWithLifecycle()
    when (val f = fetchUi) {
        FetchUi.Idle -> Unit
        is FetchUi.Running -> {
            if (!f.kind.equals(kind, ignoreCase = true)) return
            val progress = if (f.total > 0) "${f.done}/${f.total}" else "…"
            val extra = if (!f.kind.equals("ReplayGain", ignoreCase = true) && f.total > 0) " · ${f.found} found" else ""
            val head = "${f.kind} · $progress$extra"
            val detail = if (f.detail.isNotBlank()) " · ${f.detail}" else ""
            Caption("$head$detail", color = AppColors.Primary)
        }
        is FetchUi.Done -> {
            if (!f.kind.equals(kind, ignoreCase = true)) return
            Caption("Done · ${f.message}", color = AppColors.Positive)
        }
        is FetchUi.Failed -> {
            if (!f.kind.equals(kind, ignoreCase = true)) return
            Caption("Failed · ${f.message}", color = AppColors.Error)
        }
    }
}

/**
 * Multi-source artist picture settings: the lookup chain is **NetEase → TheAudioDB → fanart.tv →
 * Discogs → Deezer**, in that order, with debounced API key / token inputs, a refresh action, and
 * misses re-queried when sources widen.
 */
@Composable
private fun ArtistPicturesPanel() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val s = settings ?: return
    val sources = env.library.currentArtistSources(s)

    var showKeys by rememberSaveable { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }
    var audiodbKey by remember(s.theaudiodbKey) { mutableStateOf(s.theaudiodbKey) }
    var fanartKey by remember(s.fanartKey) { mutableStateOf(s.fanartKey) }
    var discogsToken by remember(s.discogsToken) { mutableStateOf(s.discogsToken) }
    val latestSettings by rememberUpdatedState(s)
    val latestAudiodbKey by rememberUpdatedState(audiodbKey)
    val latestFanartKey by rememberUpdatedState(fanartKey)
    val latestDiscogsToken by rememberUpdatedState(discogsToken)

    fun saveNow(
        deezer: Boolean = latestSettings.artistDeezer,
        netease: Boolean = latestSettings.artistNetease,
        theaudiodb: Boolean = latestSettings.artistTheaudiodb,
        audiodbK: String = latestAudiodbKey,
        fanart: Boolean = latestSettings.artistFanart,
        fanartK: String = latestFanartKey,
        discogs: Boolean = latestSettings.artistDiscogs,
        discogsT: String = latestDiscogsToken,
    ) {
        env.library.setArtistPictureSettings(
            ArtistPictureSettingsInput(
                deezer = deezer,
                netease = netease,
                theaudiodb = theaudiodb,
                theaudiodbKey = audiodbK,
                fanart = fanart,
                fanartKey = fanartK,
                discogs = discogs,
                discogsToken = discogsT,
            ),
        )
    }

    // The refresh feedback is a short acknowledgement; the work itself runs in the background.
    LaunchedEffect(refreshing) {
        if (refreshing) {
            delay(2_500)
            refreshing = false
        }
    }

    // Debounce key edits (400 ms) so typing does not rewrite settings or clear misses per keystroke.
    LaunchedEffect(audiodbKey, fanartKey, discogsToken) {
        val cur = latestSettings
        if (audiodbKey == cur.theaudiodbKey && fanartKey == cur.fanartKey && discogsToken == cur.discogsToken) {
            return@LaunchedEffect
        }
        delay(400)
        saveNow()
    }

    // Flush any pending key edit if the user leaves General settings before the 400 ms debounce fires.
    DisposableEffect(Unit) {
        onDispose {
            val cur = latestSettings
            if (latestAudiodbKey != cur.theaudiodbKey ||
                latestFanartKey != cur.fanartKey ||
                latestDiscogsToken != cur.discogsToken
            ) {
                saveNow()
            }
        }
    }

    SettingsPanel("Artist pictures") {
        Caption("Services asked in order for artist portraits. Adding a source or key re-checks missed artists.")
        ToggleRow(
            "NetEase",
            s.artistNetease,
            { saveNow(netease = it) },
            caption = "First choice: strong on Japanese & Chinese artists and aliases.",
        )
        AppDivider()
        ArtistSourceRow(
            label = "TheAudioDB",
            caption = "Uses free shared key 123 by default, or your supporter key.",
            checked = s.artistTheaudiodb,
            status = when {
                !s.artistTheaudiodb -> "Off" to AppColors.TextMute
                sources.theaudiodbOwnKey -> "Own key" to AppColors.Positive
                else -> "Free key" to AppColors.Positive
            },
            onCheckedChange = { saveNow(theaudiodb = it) },
        )
        if (s.artistTheaudiodb) {
            KeyInputRow(
                label = "TheAudioDB key",
                value = audiodbKey,
                placeholder = "Optional — empty uses free key",
                showKeys = showKeys,
                onToggleShow = { showKeys = !showKeys },
                onValueChange = { audiodbKey = it },
            )
        }
        AppDivider()
        ArtistSourceRow(
            label = "fanart.tv",
            caption = "Curated artist portraits via MusicBrainz ID.",
            checked = s.artistFanart,
            status = when {
                !s.artistFanart -> "Off" to AppColors.TextMute
                sources.fanartHasPersonalKey -> "Ready" to AppColors.Positive
                sources.hasBuiltinFanartKey -> "Built-in key" to AppColors.Positive
                else -> "Needs key" to AppColors.Warm
            },
            onCheckedChange = { saveNow(fanart = it) },
        )
        if (s.artistFanart) {
            KeyInputRow(
                label = "fanart.tv personal key",
                value = fanartKey,
                placeholder = if (sources.hasBuiltinFanartKey) "Optional — personal API key" else "Personal API key…",
                showKeys = showKeys,
                onToggleShow = { showKeys = !showKeys },
                onValueChange = { fanartKey = it },
            )
        }
        AppDivider()
        ArtistSourceRow(
            label = "Discogs",
            caption = "Strong on OST composers & indie labels; needs a free Personal Access Token.",
            checked = s.artistDiscogs,
            status = when {
                !s.artistDiscogs -> "Off" to AppColors.TextMute
                sources.discogsReady -> "Ready" to AppColors.Positive
                else -> "Needs token" to AppColors.Warm
            },
            onCheckedChange = { saveNow(discogs = it) },
        )
        if (s.artistDiscogs) {
            KeyInputRow(
                label = "Discogs token",
                value = discogsToken,
                placeholder = "Personal access token…",
                showKeys = showKeys,
                onToggleShow = { showKeys = !showKeys },
                onValueChange = { discogsToken = it },
            )
        }
        AppDivider()
        ToggleRow(
            "Deezer",
            s.artistDeezer,
            { saveNow(deezer = it) },
            caption = "Last resort: fast and keyless.",
        )
        AppDivider()
        AppButton(
            "Refresh artist pictures",
            onClick = {
                env.library.refreshArtistPictures()
                refreshing = true
            },
            modifier = Modifier.fillMaxWidth(),
            icon = AppIcons.Refresh,
            enabled = !refreshing,
        )
        if (refreshing) {
            Caption("Refreshing portraits from the enabled sources in the background…", color = AppColors.Primary)
        }
    }
}

@Composable
private fun ArtistSourceRow(
    label: String,
    caption: String,
    checked: Boolean,
    status: Pair<String, androidx.compose.ui.graphics.Color>,
    onCheckedChange: (Boolean) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
        ToggleRow(label, checked, onCheckedChange, caption = caption)
        Text(status.first, color = status.second, style = AppType.Badge)
    }
}

@Composable
private fun KeyInputRow(
    label: String,
    value: String,
    placeholder: String,
    showKeys: Boolean,
    onToggleShow: () -> Unit,
    onValueChange: (String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.Xs)) {
        SettingLabel(label, color = AppColors.TextDim)
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            AppTextField(
                value = value,
                onValueChange = onValueChange,
                modifier = Modifier.weight(1f),
                placeholder = placeholder,
                secure = !showKeys,
            )
            AppButton(
                if (showKeys) "Hide" else "Show",
                onClick = onToggleShow,
            )
        }
    }
}

@Composable
private fun FolderRow(name: String, onRemove: () -> Unit) {
    val shape = AppRadii.row
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Dimens.Touch)
            .clip(shape)
            .background(AppColors.SurfaceDeep, shape)
            .padding(start = Space.M, end = Space.Xs),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            name,
            modifier = Modifier.weight(1f),
            color = AppColors.Text,
            style = AppType.Numeric,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        IconTap(AppIcons.Close, "Remove folder", AppColors.TextDim, iconSize = Dimens.IconS, onClick = onRemove)
    }
}

@Composable
private fun ScanStatus(scan: ScanUi) {
    // A finished (or failed) scan / cover resync reports once, then the line clears itself.
    var hidden by remember(scan) { mutableStateOf(false) }
    LaunchedEffect(scan) {
        if (scan is ScanUi.Done || scan is ScanUi.Failed) {
            delay(SCAN_STATUS_AUTO_HIDE_MS)
            hidden = true
        }
    }
    if (hidden) return
    when (scan) {
        ScanUi.Idle -> Unit
        is ScanUi.Running -> {
            val phase = scan.phase.replaceFirstChar { it.titlecase() }
            val progress = if (scan.total > 0u) " · ${scan.scanned}/${scan.total}" else ""
            Caption("$phase$progress", color = AppColors.Primary)
        }
        is ScanUi.Done -> {
            val s = scan.summary
            val cov = if (s.covers > 0u) " · ${s.covers} covers" else ""
            Caption(
                "Done · +${s.addedTracks} added · ${s.updatedTracks} updated · -${s.removedTracks} removed$cov",
                color = AppColors.Positive,
            )
        }
        is ScanUi.Failed -> Caption("Failed · ${scan.message}", color = AppColors.Error)
    }
}

/** How long the settings scan / resync result line stays before clearing itself. */
private const val SCAN_STATUS_AUTO_HIDE_MS = 5_000L

/** `content://.../tree/primary%3AMusic` -> `primary:Music`. */
private fun folderName(treeUri: String): String {
    val segment = runCatching { Uri.parse(treeUri).lastPathSegment }.getOrNull() ?: return treeUri
    return Uri.decode(segment)
}

private fun openBatterySettings(context: android.content.Context) {
    try {
        context.startActivity(
            Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    } catch (_: ActivityNotFoundException) {
        // No such settings screen on this device.
    }
}

private fun appVersionName(context: android.content.Context): String = try {
    val pm = context.packageManager
    val info = if (Build.VERSION.SDK_INT >= 33) {
        pm.getPackageInfo(context.packageName, PackageManager.PackageInfoFlags.of(0))
    } else {
        @Suppress("DEPRECATION")
        pm.getPackageInfo(context.packageName, 0)
    }
    info.versionName ?: "?"
} catch (_: Exception) {
    "?"
}
