package dev.okarin.rustygrade.ui.screens

import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.BackupUi
import dev.okarin.rustygrade.FetchUi
import dev.okarin.rustygrade.ScanUi
import dev.okarin.rustygrade.ui.AudioOutputSettings
import dev.okarin.rustygrade.ui.FullEqualizerEditor
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.Divider
import dev.okarin.rustygrade.ui.components.OrbitButton
import dev.okarin.rustygrade.ui.components.OrbitChip
import dev.okarin.rustygrade.ui.components.OrbitTextField
import dev.okarin.rustygrade.ui.components.ScreenHeader
import dev.okarin.rustygrade.ui.components.SpectrumBar
import dev.okarin.rustygrade.ui.icons.OrbitIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.ColorSchemes
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.UiThemes
import dev.okarin.rustygrade.ui.theme.hud
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import uniffi.rustygrade_ffi.ArtistPictureSettingsInput
import uniffi.rustygrade_ffi.coreVersion

/** Settings tab: library sources and scan, appearance, audio, system and about panels. */
@Composable
fun SettingsScreen() {
    val env = LocalEnv.current
    val context = LocalContext.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val library by env.library.library.collectAsStateWithLifecycle()
    val scan by env.library.scan.collectAsStateWithLifecycle()
    val appVersion = remember { appVersionName(context) }

    val status = hud("VER") + " $appVersion"
    val section = env.nav.settingsSection

    Column(Modifier.fillMaxSize()) {
        ScreenHeader("SYSTEM_CONFIG", status = status)
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = Space.Gutter, vertical = Space.Xs),
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            OrbitChip("GENERAL", active = section == 0, onClick = { env.nav.settingsSection = 0 })
            OrbitChip("EQUALIZER", active = section == 1, onClick = { env.nav.settingsSection = 1 })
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
                SettingsPanel("EQUALIZER") {
                    FullEqualizerEditor()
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
            SettingsPanel("LIBRARY") {
                val s = settings
                if (s != null) {
                    ToggleRow(
                        "MEDIASTORE",
                        s.useMediaStore,
                        { env.library.setUseMediaStore(it) },
                        caption = "Index device audio.",
                    )
                    ToggleRow(
                        "SCAN ON STARTUP",
                        s.scanOnStartup,
                        { env.library.setScanOnStartup(it) },
                        caption = "Scan library on launch.",
                    )
                    ToggleRow(
                        "AUTO-SCAN REPLAYGAIN",
                        s.autoReplayGain,
                        { env.library.setAutoReplayGain(it) },
                        caption = "Auto-scan EBU R128 on new tracks.",
                    )
                    if (s.safTrees.isEmpty()) {
                        Caption(hud("NO FOLDERS ADDED"))
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(Space.Xs)) {
                            s.safTrees.forEach { uri ->
                                FolderRow(folderName(uri), onRemove = { env.library.removeTreeAndRescan(uri) })
                            }
                        }
                    }
                    Divider()
                }

                val running = scan is ScanUi.Running
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
                    OrbitButton("ADD FOLDER", onClick = { env.addFolder() }, modifier = Modifier.weight(1f), icon = OrbitIcons.Folderplus)
                    if (running) {
                        OrbitButton("CANCEL", onClick = { env.library.cancelScan() }, modifier = Modifier.weight(1f), danger = true)
                    } else {
                        OrbitButton("RESCAN", onClick = { env.scan() }, modifier = Modifier.weight(1f), primary = true)
                    }
                }
                OrbitButton(
                    "RESYNC COVERS",
                    onClick = { env.library.resyncCovers() },
                    modifier = Modifier.fillMaxWidth(),
                    icon = OrbitIcons.Refresh,
                    enabled = !running,
                )
                ScanStatus(scan)
            }

            SettingsPanel("APPEARANCE") {
                val s = settings
                if (s != null) {
                    val isMaterialTheme = s.uiTheme == UiThemes.MATERIAL
                    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                        SettingLabel("THEME")
                        Row(horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
                            OrbitChip(
                                "LONETRAIL",
                                active = !isMaterialTheme,
                                onClick = { env.library.setUiTheme(UiThemes.LONETRAIL) },
                            )
                            OrbitChip(
                                "MATERIAL",
                                active = isMaterialTheme,
                                onClick = { env.library.setUiTheme(UiThemes.MATERIAL) },
                            )
                        }
                        Caption("Lonetrail terminal HUD or Material 3 surfaces from the cover palette.")
                    }
                    Divider()
                    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                        SettingLabel("COLOR SCHEME", color = if (isMaterialTheme) Orbit.Text else Orbit.TextMute)
                        Row(horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
                            listOf(
                                ColorSchemes.SYSTEM to "SYSTEM",
                                ColorSchemes.DARK to "DARK",
                                ColorSchemes.LIGHT to "LIGHT",
                            ).forEach { (key, label) ->
                                OrbitChip(
                                    label,
                                    active = s.colorScheme == key,
                                    onClick = { env.library.setColorScheme(key) },
                                    enabled = isMaterialTheme,
                                )
                            }
                        }
                        Caption(
                            if (isMaterialTheme) {
                                "Follows Android or forces dark / light Material."
                            } else {
                                "Available when the Material theme is selected."
                            },
                        )
                    }
                    Divider()
                    ToggleRow(
                        "DYNAMIC COVER ACCENT",
                        s.accentFromCover,
                        { env.library.setAccentFromCover(it) },
                        caption = "Tint UI from playing cover.",
                    )
                }
            }

            SettingsPanel("AUDIO") {
                AudioOutputSettings(onOpenEqualizer = { env.nav.settingsSection = 1 })
            }

            FetchAnalyzePanel()

            ArtistPicturesPanel()

            BackupSyncPanel()

            SettingsPanel("SYSTEM") {
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.M),
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                        SettingLabel("BATTERY OPTIMISATION")
                        Caption("Exempt app if background playback stops.")
                    }
                    OrbitButton("OPEN", onClick = { openBatterySettings(context) })
                }
            }

            SettingsPanel("ABOUT") {
                val coreVer = remember { coreVersion() }
                val material = Orbit.IsMaterial
                Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                    Text(
                        buildAnnotatedString {
                            withStyle(SpanStyle(color = Orbit.Text, fontWeight = FontWeight.Bold)) {
                                append(if (material) "Rustygrade" else "RUSTYGRADE")
                            }
                            withStyle(SpanStyle(color = Orbit.TextMute)) {
                                append(if (material) " · " else " // ")
                            }
                            withStyle(SpanStyle(color = Orbit.Teal)) {
                                append(if (material) "v$coreVer" else "VER $coreVer")
                            }
                        },
                        style = OrbitType.Hud,
                    )
                    SpectrumBar()
                }
                Caption(hud("APP VERSION") + " $appVersion")
            }
            Spacer(Modifier.height(Space.S))
        }
    }
}

/** Batch online lyrics/cover lookup and in-process EBU R128 ReplayGain scanner. */
@Composable
private fun FetchAnalyzePanel() {
    val env = LocalEnv.current
    val fetchUi by env.library.fetchUi.collectAsStateWithLifecycle()
    val scan by env.library.scan.collectAsStateWithLifecycle()
    val library by env.library.library.collectAsStateWithLifecycle()
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val running = fetchUi is FetchUi.Running
    val canStart = !running && scan !is ScanUi.Running && (library?.trackCount ?: 0u) > 0u

    SettingsPanel("FETCH_&_ANALYZE") {
        Caption("Fetch missing lyrics/covers or scan EBU R128 ReplayGain.")
        settings?.let { s ->
            SettingLabel("ARTWORK SOURCES")
            Row(horizontalArrangement = Arrangement.spacedBy(Space.Compact)) {
                OrbitChip("ITUNES", s.artworkItunes, {
                    env.library.setArtworkSources(!s.artworkItunes, s.artworkDeezer, s.artworkMusicbrainz)
                })
                OrbitChip("DEEZER", s.artworkDeezer, {
                    env.library.setArtworkSources(s.artworkItunes, !s.artworkDeezer, s.artworkMusicbrainz)
                })
                OrbitChip("MUSICBRAINZ", s.artworkMusicbrainz, {
                    env.library.setArtworkSources(s.artworkItunes, s.artworkDeezer, !s.artworkMusicbrainz)
                })
            }
            Divider()
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
            OrbitButton(
                "FETCH LYRICS",
                onClick = { env.library.fetchMissingLyrics() },
                modifier = Modifier.weight(1f),
                icon = OrbitIcons.Download,
                enabled = canStart,
            )
            OrbitButton(
                "FETCH COVERS",
                onClick = { env.library.fetchMissingCovers() },
                modifier = Modifier.weight(1f),
                icon = OrbitIcons.Image,
                enabled = canStart,
            )
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
            OrbitButton(
                "SCAN REPLAYGAIN",
                onClick = { env.library.scanReplayGain(forceAll = false) },
                modifier = Modifier.weight(1f),
                icon = OrbitIcons.Sliders,
                primary = true,
                enabled = canStart,
            )
            if (running) {
                OrbitButton(
                    "CANCEL",
                    onClick = { env.library.cancelFetch() },
                    modifier = Modifier.weight(1f),
                    danger = true,
                )
            } else {
                OrbitButton(
                    "RESCAN ALL RG",
                    onClick = { env.library.scanReplayGain(forceAll = true) },
                    modifier = Modifier.weight(1f),
                    icon = OrbitIcons.Refresh,
                    enabled = canStart,
                )
            }
        }
        val sep = if (Orbit.IsMaterial) " · " else " // "
        when (val f = fetchUi) {
            FetchUi.Idle -> Unit
            is FetchUi.Running -> {
                val progress = if (f.total > 0) "${f.done}/${f.total}" else "…"
                val extra = if (f.kind != "REPLAYGAIN" && f.total > 0) " // ${f.found} FOUND" else ""
                val head = hud("${f.kind} // $progress$extra")
                val detail = if (f.detail.isNotBlank()) "$sep${f.detail}" else ""
                Caption("$head$detail", color = Orbit.Gold)
            }
            is FetchUi.Done -> Caption("${hud("DONE")}$sep${f.message.text}", color = Orbit.Teal)
            is FetchUi.Failed -> Caption("${hud("FAILED")}$sep${f.message.text}", color = Orbit.Danger)
        }
    }
}

/**
 * Multi-source artist picture settings (mirrors Linux `540520e` `ARTIST_PICTURES`):
 * toggles for Deezer, NetEase, TheAudioDB, fanart.tv and Discogs, plus debounced API key / token
 * inputs with a Show/Hide toggle. Turning a source on or entering a new key re-queries misses.
 */
@Composable
private fun ArtistPicturesPanel() {
    val env = LocalEnv.current
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val s = settings ?: return
    val sources = env.library.currentArtistSources(s)

    var showKeys by rememberSaveable { mutableStateOf(false) }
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

    SettingsPanel("ARTIST_PICTURES") {
        Caption("Services asked in order for artist portraits. Adding a source or key re-checks missed artists.")
        ToggleRow(
            "DEEZER",
            s.artistDeezer,
            { saveNow(deezer = it) },
            caption = "Fast, no key required.",
        )
        ToggleRow(
            "NETEASE",
            s.artistNetease,
            { saveNow(netease = it) },
            caption = "Strong on Japanese & Chinese artists and aliases.",
        )
        Divider()
        ArtistSourceRow(
            label = "THEAUDIODB",
            caption = "Uses free shared key 123 by default, or your supporter key.",
            checked = s.artistTheaudiodb,
            status = when {
                !s.artistTheaudiodb -> "OFF" to Orbit.TextMute
                sources.theaudiodbOwnKey -> "OWN KEY" to Orbit.Teal
                else -> "FREE KEY" to Orbit.Teal
            },
            onCheckedChange = { saveNow(theaudiodb = it) },
        )
        if (s.artistTheaudiodb) {
            KeyInputRow(
                label = "THEAUDIODB KEY",
                value = audiodbKey,
                placeholder = "OPTIONAL — EMPTY USES FREE KEY",
                showKeys = showKeys,
                onToggleShow = { showKeys = !showKeys },
                onValueChange = { audiodbKey = it },
            )
        }
        Divider()
        ArtistSourceRow(
            label = "FANART.TV",
            caption = "Curated artist portraits via MusicBrainz ID.",
            checked = s.artistFanart,
            status = when {
                !s.artistFanart -> "OFF" to Orbit.TextMute
                sources.fanartHasPersonalKey -> "READY" to Orbit.Teal
                sources.hasBuiltinFanartKey -> "BUILT-IN KEY" to Orbit.Teal
                else -> "NEEDS KEY" to Orbit.Gold
            },
            onCheckedChange = { saveNow(fanart = it) },
        )
        if (s.artistFanart) {
            KeyInputRow(
                label = "FANART.TV PERSONAL KEY",
                value = fanartKey,
                placeholder = if (sources.hasBuiltinFanartKey) "OPTIONAL — PERSONAL API KEY" else "PERSONAL API KEY…",
                showKeys = showKeys,
                onToggleShow = { showKeys = !showKeys },
                onValueChange = { fanartKey = it },
            )
        }
        Divider()
        ArtistSourceRow(
            label = "DISCOGS",
            caption = "Strong on OST composers & indie labels; needs a free Personal Access Token.",
            checked = s.artistDiscogs,
            status = when {
                !s.artistDiscogs -> "OFF" to Orbit.TextMute
                sources.discogsReady -> "READY" to Orbit.Teal
                else -> "NEEDS TOKEN" to Orbit.Gold
            },
            onCheckedChange = { saveNow(discogs = it) },
        )
        if (s.artistDiscogs) {
            KeyInputRow(
                label = "DISCOGS TOKEN",
                value = discogsToken,
                placeholder = "PERSONAL ACCESS TOKEN…",
                showKeys = showKeys,
                onToggleShow = { showKeys = !showKeys },
                onValueChange = { discogsToken = it },
            )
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
        Text(hud(status.first), color = status.second, style = OrbitType.Badge)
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
        SettingLabel(label, color = Orbit.TextDim)
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            OrbitTextField(
                value = value,
                onValueChange = onValueChange,
                modifier = Modifier.weight(1f),
                placeholder = placeholder,
                secure = !showKeys,
            )
            OrbitButton(
                if (showKeys) "HIDE" else "SHOW",
                onClick = onToggleShow,
            )
        }
    }
}

/** Backup & sync panel: ZIP export/import compatible with `~/.rustygrade`. */
@Composable
private fun BackupSyncPanel() {
    val env = LocalEnv.current
    val backupUi by env.library.backupUi.collectAsStateWithLifecycle()
    val pendingReplace by env.library.pendingReplace.collectAsStateWithLifecycle()
    val library by env.library.library.collectAsStateWithLifecycle()
    var replaceMode by rememberSaveable { mutableStateOf(false) }
    var sourceRoot by rememberSaveable { mutableStateOf("") }
    var advancedExpanded by rememberSaveable { mutableStateOf(false) }
    val showSourceRoot = advancedExpanded || sourceRoot.isNotEmpty()
    val busy = backupUi is BackupUi.Busy

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri: Uri? ->
        if (uri != null && !busy) env.library.exportBackup(uri)
    }

    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null || busy) return@rememberLauncherForActivityResult
        if (replaceMode) {
            env.library.inspectBackupForReplace(uri)
        } else {
            env.library.importBackup(uri, replace = false, sourceRoot = sourceRoot)
        }
    }

    SettingsPanel("BACKUP_&_SYNC") {
        Caption("Export or import playlists, stats, and settings (.zip).")
        if (library?.trackCount == 0u) {
            Caption("Imported paths remap automatically after scanning.", color = Orbit.Gold)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Space.S)) {
            OrbitChip("MERGE", !replaceMode, { if (!busy) replaceMode = false })
            OrbitChip("REPLACE", replaceMode, { if (!busy) replaceMode = true })
        }
        Caption(
            if (replaceMode) "Overwrites existing data." else "Adds new items, keeps higher play counts.",
        )
        Divider()
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = Dimens.Touch)
                .pressable(pressedScale = 0.985f) { advancedExpanded = !showSourceRoot },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            Text(
                hud("ADVANCED: DESKTOP MUSIC ROOT"),
                modifier = Modifier.weight(1f),
                color = Orbit.TextDim,
                style = OrbitType.Kicker,
            )
            Text(
                if (showSourceRoot) "−" else "+",
                color = Orbit.Gold,
                style = OrbitType.ScreenTitle,
            )
        }
        if (showSourceRoot) {
            OrbitTextField(
                value = sourceRoot,
                onValueChange = { sourceRoot = it },
                modifier = Modifier.fillMaxWidth(),
                placeholder = "AUTO-DETECT (E.G. /HOME/USER/MUSIC)",
            )
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
            OrbitButton(
                "EXPORT ZIP",
                onClick = {
                    val stamp = SimpleDateFormat("yyyyMMdd", Locale.US).format(Date())
                    exportLauncher.launch("rustygrade-backup-$stamp.zip")
                },
                modifier = Modifier.weight(1f),
                icon = OrbitIcons.Download,
                enabled = !busy,
            )
            OrbitButton(
                "IMPORT ZIP",
                onClick = {
                    importLauncher.launch(
                        arrayOf("application/zip", "application/x-zip-compressed", "application/octet-stream"),
                    )
                },
                modifier = Modifier.weight(1f),
                icon = OrbitIcons.Upload,
                primary = true,
                enabled = !busy,
            )
        }
        when (val b = backupUi) {
            BackupUi.Idle -> Unit
            BackupUi.Busy -> Caption(hud("PROCESSING BACKUP..."), color = Orbit.Gold)
            is BackupUi.Done -> Caption(b.message.text, color = Orbit.Teal)
            is BackupUi.Failed -> Caption(b.message.text, color = Orbit.Danger)
        }
    }

    pendingReplace?.let { pending ->
        val p = pending.preview
        val material = Orbit.IsMaterial
        val title = hud(if (p.isSinglePlaylistExport) "SINGLE PLAYLIST ARCHIVE" else "WARNING")
        val message = if (p.isSinglePlaylistExport) {
            val plName = p.singlePlaylistName ?: if (material) "Playlist" else "PLAYLIST"
            if (material) {
                "This archive only exports one playlist (\"$plName\", 0 favorites, 0 smart playlists).\n\n" +
                    "Replacing will wipe all existing playlists, favorites and custom smart playlists."
            } else {
                "THIS ARCHIVE ONLY EXPORTS ONE PLAYLIST (\"$plName\", 0 FAVORITES, 0 SMART PLAYLISTS).\n\n" +
                    "REPLACING WILL WIPE ALL EXISTING PLAYLISTS, FAVORITES AND CUSTOM SMART PLAYLISTS."
            }
        } else {
            val sections = buildList {
                if (p.hasCollections) add("${p.playlistCount} PLAYLISTS · ${p.likedCount} LIKED · ${p.smartPlaylistCount} SMART")
                if (p.hasStats) add("PLAY STATS")
                if (p.hasSettings) add("SETTINGS")
                if (p.coverCount > 0u) add("${p.coverCount} COVERS")
            }.joinToString(" · ")
            hud("REPLACE CURRENT DATA WITH ARCHIVE ($sections)? THIS CANNOT BE UNDONE.")
        }
        AlertDialog(
            onDismissRequest = { env.library.dismissPendingReplace() },
            shape = Orbit.Shapes.dialog,
            containerColor = Orbit.Raised,
            title = {
                Text(title, color = Orbit.Danger, style = OrbitType.ScreenTitle)
            },
            text = { Text(message, color = Orbit.Text, style = OrbitType.Body) },
            confirmButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(Space.S)) {
                    if (p.isSinglePlaylistExport) {
                        TextButton(onClick = { env.library.confirmPendingImport(replace = false, sourceRoot = sourceRoot) }) {
                            Text(hud("MERGE INSTEAD"), color = Orbit.Teal, style = OrbitType.Button)
                        }
                    }
                    TextButton(onClick = { env.library.confirmPendingImport(replace = true, sourceRoot = sourceRoot) }) {
                        Text(hud(if (p.isSinglePlaylistExport) "REPLACE ALL" else "REPLACE"), color = Orbit.Danger, style = OrbitType.Button)
                    }
                }
            },
            dismissButton = {
                TextButton(onClick = { env.library.dismissPendingReplace() }) {
                    Text(hud("CANCEL"), color = Orbit.TextDim, style = OrbitType.Button)
                }
            },
        )
    }
}

@Composable
private fun FolderRow(name: String, onRemove: () -> Unit) {
    val shape = Orbit.Shapes.row
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Dimens.Touch)
            .clip(shape)
            .background(Orbit.PanelDeep, shape)
            .border(BorderStroke(Dimens.Stroke, Orbit.LineSoft), shape)
            .padding(start = Space.M, end = Space.Xs),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            name,
            modifier = Modifier.weight(1f),
            color = Orbit.Text,
            style = OrbitType.Numeric,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Box(Modifier.size(Dimens.Touch).clip(Orbit.Shapes.icon).pressable(pressedScale = 0.9f, onClick = onRemove), contentAlignment = Alignment.Center) {
            Icon(OrbitIcons.X, "Remove folder", tint = Orbit.TextDim, modifier = Modifier.size(Dimens.IconS))
        }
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
        is ScanUi.Running -> Caption(
            hud("SCANNING // ${scan.phase.uppercase()} // ${scan.scanned}/${scan.total}"),
            color = Orbit.Gold,
        )
        is ScanUi.Done -> {
            val s = scan.summary
            val cov = if (s.covers > 0u) " // ${s.covers} COVERS" else ""
            Caption(
                hud("DONE // +${s.addedTracks} ADDED // ${s.updatedTracks} UPDATED // -${s.removedTracks} REMOVED$cov"),
                color = Orbit.Teal,
            )
        }
        is ScanUi.Failed -> Caption(hud("FAILED // ${scan.message}"), color = Orbit.Danger)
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
