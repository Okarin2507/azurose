package dev.okarin.rustygrade.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.BackupUi
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.Divider
import dev.okarin.rustygrade.ui.components.OrbitButton
import dev.okarin.rustygrade.ui.components.OrbitChip
import dev.okarin.rustygrade.ui.components.OrbitTextField
import dev.okarin.rustygrade.ui.icons.OrbitIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.hud
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Backup ZIP export / import, launched from the Playlists tab (Linux `de8daec` keeps backup actions
 * with collections, not in system settings). Compatible with `~/.rustygrade`.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun BackupSheet(onDismiss: () -> Unit) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        shape = Orbit.Shapes.sheet,
        containerColor = Orbit.PanelDeep,
        contentColor = Orbit.Text,
        dragHandle = { BottomSheetDefaults.DragHandle(color = Orbit.Line) },
    ) {
        Column(
            Modifier
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = Space.Gutter)
                .padding(bottom = Space.Xl),
            verticalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            BackupContent()
        }
    }
}

@Composable
private fun BackupContent() {
    val env = LocalEnv.current
    val backupUi by env.library.backupUi.collectAsStateWithLifecycle()
    val pendingReplace by env.library.pendingReplace.collectAsStateWithLifecycle()
    val library by env.library.library.collectAsStateWithLifecycle()
    var replaceMode by rememberSaveable { mutableStateOf(false) }
    var sourceRoot by rememberSaveable { mutableStateOf("") }
    var advancedExpanded by rememberSaveable { mutableStateOf(false) }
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
                .pressable(pressedScale = 0.985f) { advancedExpanded = !advancedExpanded }
                .padding(vertical = Space.S),
            verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            Text(
                hud("ADVANCED: DESKTOP MUSIC ROOT"),
                modifier = Modifier.weight(1f),
                color = Orbit.TextDim,
                style = OrbitType.Kicker,
            )
            Text(
                if (advancedExpanded) "−" else "+",
                color = Orbit.Gold,
                style = OrbitType.ScreenTitle,
            )
        }
        if (advancedExpanded) {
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
