package dev.okarin.rustygrade.ui.screens

import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.PlaylistIoUi
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.AppButton
import dev.okarin.rustygrade.ui.components.AppDivider
import dev.okarin.rustygrade.ui.components.ConfirmDialog
import dev.okarin.rustygrade.ui.components.IconTap
import dev.okarin.rustygrade.ui.components.ScreenHeader
import dev.okarin.rustygrade.ui.components.SectionTitle
import dev.okarin.rustygrade.ui.components.pluralCount
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.io
import dev.okarin.rustygrade.ui.motion.enterOnce
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.motion.rememberEnterScope
import dev.okarin.rustygrade.ui.nav.PlaylistKind
import dev.okarin.rustygrade.ui.nav.Route
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.withAlpha
import kotlinx.coroutines.launch
import uniffi.rustygrade_ffi.PlaylistInfo
import uniffi.rustygrade_ffi.SmartPlaylistInfo

/** Lead tile of a playlist row (cover or icon block). */
private val RowTile = 56.dp

/**
 * The Playlists tab: Favorites, custom playlists and smart playlists in one scrolling list, each
 * section with a New button and an empty-state hint.
 */
@Composable
fun PlaylistsScreen() {
    val env = LocalEnv.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val snapshot by env.collections.collections.collectAsStateWithLifecycle()
    val ioUi by env.collections.ioUi.collectAsStateWithLifecycle()
    var naming by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf<PlaylistInfo?>(null) }
    var deletingCustom by remember { mutableStateOf<PlaylistInfo?>(null) }
    var deletingSmart by remember { mutableStateOf<SmartPlaylistInfo?>(null) }
    var importSheetOpen by remember { mutableStateOf(false) }
    var remoteImportOpen by remember { mutableStateOf(false) }
    var backupOpen by remember { mutableStateOf(false) }

    val currentCollections by rememberUpdatedState(env.collections)
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            currentCollections.importPlaylistFile(uri)
        }
    }

    fun say(msg: String) = Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()

    fun withSmartIds(id: Long, then: (List<String>) -> Unit) {
        scope.launch {
            val ids = io { runCatching { env.engine.smartPlaylistTracks(id).map { it.id } }.getOrDefault(emptyList()) }
            if (ids.isEmpty()) say("No matching tracks") else then(ids)
        }
    }

    val likedIds = snapshot?.liked.orEmpty()
    val likedCount = likedIds.size
    val playlists = snapshot?.playlists.orEmpty()
    val smart = snapshot?.smart.orEmpty()
    val importing = ioUi is PlaylistIoUi.Busy
    val enter = rememberEnterScope()

    Column(Modifier.fillMaxSize()) {
        ScreenHeader("Playlists") {
            AppButton(
                label = if (importing) "Importing…" else "Import",
                onClick = { importSheetOpen = true },
                modifier = Modifier.padding(end = Space.S),
                icon = AppIcons.Upload,
                enabled = !importing,
            )
            AppButton(
                label = "Backup",
                onClick = { backupOpen = true },
                modifier = Modifier.padding(end = Space.Xs),
                icon = AppIcons.Download,
            )
        }
        when (val status = ioUi) {
            PlaylistIoUi.Idle -> Unit
            is PlaylistIoUi.Busy -> IoStatusBanner(status.message, AppColors.Primary, onDismiss = null)
            is PlaylistIoUi.Done -> IoStatusBanner(status.message, AppColors.Positive, onDismiss = { env.collections.clearIoStatus() })
            is PlaylistIoUi.Failed -> IoStatusBanner(status.message, AppColors.Error, onDismiss = { env.collections.clearIoStatus() }, danger = true)
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Space.Xl)) {
            item(key = "favorites", contentType = "playlist") {
                var favMenu by remember { mutableStateOf(false) }
                ListRow(
                    onClick = { env.nav.push(Route.Playlist(PlaylistKind.Favorites)) },
                    modifier = Modifier.enterOnce(enter, "favorites"),
                    lead = { IconBlock(AppIcons.Favorite, AppColors.Error, RowTile) },
                    title = "Favorites",
                    subtitle = pluralCount(likedCount, "track", "tracks"),
                    menu = {
                        PlaylistOverflow(expanded = favMenu, onOpen = { favMenu = true }, onDismiss = { favMenu = false }) {
                            MenuItem("Play", enabled = likedIds.isNotEmpty()) { favMenu = false; env.playback.playTracks(likedIds, null) }
                            MenuItem("Shuffle", enabled = likedIds.isNotEmpty()) { favMenu = false; env.playback.playTracksShuffled(likedIds) }
                        }
                    },
                )
            }

            item(key = "head-playlists", contentType = "section") {
                SectionHeader("Playlists", onNew = { naming = true })
            }
            if (playlists.isEmpty()) {
                item(key = "empty-playlists", contentType = "hint") { Hint("No playlists yet · Tap New to create one") }
            } else {
                items(playlists, key = { "pl-${it.id}" }, contentType = { "playlist" }) { playlist ->
                    PlaylistRow(
                        playlist = playlist,
                        modifier = Modifier.enterOnce(enter, "pl-${playlist.id}"),
                        onPlay = { env.playback.playTracks(playlist.trackIds, null) },
                        onShuffle = { env.playback.playTracksShuffled(playlist.trackIds) },
                        onPlayNext = { env.playback.playNext(playlist.trackIds); say("Plays next") },
                        onEnqueue = { env.playback.enqueue(playlist.trackIds); say("Added to queue") },
                        onRename = { renaming = playlist },
                        onDelete = { deletingCustom = playlist },
                    )
                }
            }

            item(key = "head-smart", contentType = "section") {
                SectionHeader("Smart playlists", onNew = { env.nav.push(Route.SmartEditor(0)) })
            }
            if (smart.isEmpty()) {
                item(key = "empty-smart", contentType = "hint") { Hint("No smart playlists · Rules build them from your library") }
            } else {
                items(smart, key = { "sm-${it.id}" }, contentType = { "playlist" }) { playlist ->
                    SmartRow(
                        playlist = playlist,
                        modifier = Modifier.enterOnce(enter, "sm-${playlist.id}"),
                        onPlay = { withSmartIds(playlist.id) { env.playback.playTracks(it, null) } },
                        onShuffle = { withSmartIds(playlist.id) { env.playback.playTracksShuffled(it) } },
                        onEdit = { env.nav.push(Route.SmartEditor(playlist.id)) },
                        onDelete = { deletingSmart = playlist },
                    )
                }
            }
        }
    }

    if (naming) {
        NameDialog(
            title = "New playlist",
            initial = "",
            confirmLabel = "Create",
            onConfirm = { name ->
                naming = false
                env.collections.createPlaylist(name) { created ->
                    env.nav.push(Route.Playlist(PlaylistKind.Custom(created.id)))
                }
            },
            onDismiss = { naming = false },
        )
    }

    renaming?.let { pl ->
        NameDialog(
            title = "Rename playlist",
            initial = pl.name,
            confirmLabel = "Rename",
            onConfirm = { name ->
                renaming = null
                env.collections.renamePlaylist(pl.id, name)
            },
            onDismiss = { renaming = null },
        )
    }

    deletingCustom?.let { pl ->
        ConfirmDialog(
            message = "Delete \"${pl.name}\"? This cannot be undone.",
            confirmLabel = "Delete",
            onConfirm = {
                deletingCustom = null
                env.collections.deletePlaylist(pl.id)
            },
            onDismiss = { deletingCustom = null },
        )
    }

    deletingSmart?.let { sm ->
        ConfirmDialog(
            message = "Delete \"${sm.name}\"? This cannot be undone.",
            confirmLabel = "Delete",
            onConfirm = {
                deletingSmart = null
                env.collections.deleteSmart(sm.id)
            },
            onDismiss = { deletingSmart = null },
        )
    }

    if (importSheetOpen) {
        PlaylistImportSheet(
            onImportFile = {
                importSheetOpen = false
                importLauncher.launch(arrayOf("*/*"))
            },
            onImportRemote = {
                importSheetOpen = false
                remoteImportOpen = true
            },
            onOpenBackup = {
                importSheetOpen = false
                backupOpen = true
            },
            onDismiss = { importSheetOpen = false },
        )
    }

    if (remoteImportOpen) {
        RemotePlaylistImportSheet(
            onDismiss = {
                remoteImportOpen = false
                env.collections.clearRemoteImport()
            },
        )
    }

    if (backupOpen) {
        BackupSheet(onDismiss = { backupOpen = false })
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlaylistImportSheet(
    onImportFile: () -> Unit,
    onImportRemote: () -> Unit,
    onOpenBackup: () -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberBottomSheetState(
            initialValue = SheetValue.Hidden,
            enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded),
        ),
        shape = AppRadii.sheet,
        containerColor = AppColors.SurfaceDeep,
        contentColor = AppColors.Text,
        dragHandle = { BottomSheetDefaults.DragHandle(color = AppColors.Line) },
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = Space.Gutter)
                .padding(bottom = Space.Xl),
            verticalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            SectionTitle("Import")
            ImportOptionRow(
                title = "Playlist file",
                caption = "Import an .m3u, .m3u8, or single-playlist .zip file.",
                icon = AppIcons.Upload,
                onClick = onImportFile,
            )
            ImportOptionRow(
                title = "Spotify / YouTube Music",
                caption = "Match a public playlist link against your local library.",
                icon = AppIcons.QueueMusic,
                onClick = onImportRemote,
            )
            ImportOptionRow(
                title = "Restore backup",
                caption = "Import playlists, favorites, stats, and settings from a .zip backup.",
                icon = AppIcons.Download,
                onClick = onOpenBackup,
            )
        }
    }
}

@Composable
private fun ImportOptionRow(
    title: String,
    caption: String,
    icon: ImageVector,
    onClick: () -> Unit,
) {
    val shape = AppRadii.card
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(AppColors.Surface, shape)
            .pressable(pressedScale = 0.985f, onClick = onClick)
            .padding(horizontal = Space.M, vertical = Space.M),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.M),
    ) {
        Box(
            Modifier
                .size(Dimens.Touch)
                .clip(AppRadii.cover)
                .background(AppColors.Primary.withAlpha(Alpha.Wash)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, null, tint = AppColors.Primary, modifier = Modifier.size(Dimens.IconM))
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
            Text(title, color = AppColors.Text, style = AppType.Button, maxLines = 1)
            Text(caption, color = AppColors.TextDim, style = AppType.RowMeta)
        }
    }
}

@Composable
private fun SectionHeader(title: String, onNew: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(start = Space.Gutter, end = Space.Gutter, top = 22.dp, bottom = Dimens.RowPadV),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SectionTitle(title, Modifier.weight(1f))
        AppButton("New", onClick = onNew, icon = AppIcons.Add)
    }
}

@Composable
private fun Hint(text: String) {
    Text(
        text,
        modifier = Modifier.fillMaxWidth().padding(horizontal = Space.Gutter, vertical = Space.M),
        color = AppColors.TextDim,
        style = AppType.Body,
    )
}

@Composable
private fun PlaylistRow(
    playlist: PlaylistInfo,
    modifier: Modifier = Modifier,
    onPlay: () -> Unit,
    onShuffle: () -> Unit,
    onPlayNext: () -> Unit,
    onEnqueue: () -> Unit,
    onRename: () -> Unit,
    onDelete: () -> Unit,
) {
    val env = LocalEnv.current
    var menu by remember { mutableStateOf(false) }
    val hasTracks = playlist.trackIds.isNotEmpty()
    ListRow(
        onClick = { env.nav.push(Route.Playlist(PlaylistKind.Custom(playlist.id))) },
        modifier = modifier,
        lead = { FramedCover(playlist.coverPath, RowTile) },
        title = playlist.name,
        subtitle = pluralCount(playlist.trackIds.size, "track", "tracks"),
        menu = {
            PlaylistOverflow(expanded = menu, onOpen = { menu = true }, onDismiss = { menu = false }) {
                MenuItem("Play", enabled = hasTracks) { menu = false; onPlay() }
                MenuItem("Shuffle", enabled = hasTracks) { menu = false; onShuffle() }
                MenuItem("Play next", enabled = hasTracks) { menu = false; onPlayNext() }
                MenuItem("Add to queue", enabled = hasTracks) { menu = false; onEnqueue() }
                MenuItem("Rename") { menu = false; onRename() }
                MenuItem("Delete", danger = true) { menu = false; onDelete() }
            }
        },
    )
}

@Composable
private fun SmartRow(
    playlist: SmartPlaylistInfo,
    modifier: Modifier = Modifier,
    onPlay: () -> Unit,
    onShuffle: () -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
) {
    val env = LocalEnv.current
    var menu by remember { mutableStateOf(false) }
    val mode = if (playlist.matchAll) "Match all" else "Match any"
    val rules = playlist.rules.size
    ListRow(
        onClick = { env.nav.push(Route.Playlist(PlaylistKind.Smart(playlist.id))) },
        modifier = modifier,
        lead = { IconBlock(AppIcons.FilterList, AppColors.Warm, RowTile) },
        title = playlist.name,
        subtitle = "$mode · $rules ${if (rules == 1) "rule" else "rules"}",
        menu = {
            PlaylistOverflow(expanded = menu, onOpen = { menu = true }, onDismiss = { menu = false }) {
                MenuItem("Play") { menu = false; onPlay() }
                MenuItem("Shuffle") { menu = false; onShuffle() }
                MenuItem("Edit") { menu = false; onEdit() }
                MenuItem("Delete", danger = true) { menu = false; onDelete() }
            }
        },
    )
}

@Composable
private fun ListRow(
    onClick: () -> Unit,
    lead: @Composable () -> Unit,
    title: String,
    subtitle: String,
    menu: @Composable () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .pressable(pressedScale = 0.985f, onClick = onClick)
                .padding(start = Space.Gutter, end = Space.Xs, top = Dimens.RowPadV, bottom = Dimens.RowPadV),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.RowGap),
        ) {
            lead()
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                Text(
                    title,
                    color = AppColors.Text,
                    style = AppType.RowTitle,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    subtitle,
                    color = AppColors.TextDim,
                    style = AppType.RowMeta,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            menu()
        }
        AppDivider(Modifier.padding(horizontal = Space.Gutter))
    }
}

@Composable
private fun PlaylistOverflow(
    expanded: Boolean,
    onOpen: () -> Unit,
    onDismiss: () -> Unit,
    content: @Composable () -> Unit,
) {
    Box {
        IconTap(AppIcons.MoreVert, "Playlist actions", AppColors.TextDim, onClick = onOpen)
        DropdownMenu(
            expanded = expanded,
            onDismissRequest = onDismiss,
            shape = AppRadii.menu,
            containerColor = AppColors.Raised,
        ) {
            content()
        }
    }
}

@Composable
private fun MenuItem(label: String, enabled: Boolean = true, danger: Boolean = false, onClick: () -> Unit) {
    DropdownMenuItem(
        text = {
            Text(
                label,
                color = when {
                    !enabled -> AppColors.TextMute
                    danger -> AppColors.Error
                    else -> AppColors.Text
                },
                style = AppType.RowTitle,
            )
        },
        enabled = enabled,
        onClick = onClick,
    )
}
