package dev.okarin.rustygrade.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.ScanUi
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.AppButton
import dev.okarin.rustygrade.ui.components.AppDivider
import dev.okarin.rustygrade.ui.components.ConfirmDialog
import dev.okarin.rustygrade.ui.components.EmptyMessage
import dev.okarin.rustygrade.ui.components.IconTap
import dev.okarin.rustygrade.ui.components.pluralCount
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.io
import dev.okarin.rustygrade.ui.motion.enterOnce
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.motion.rememberEnterScope
import dev.okarin.rustygrade.ui.nav.Route
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.LocalAccent
import dev.okarin.rustygrade.ui.theme.Space
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import uniffi.rustygrade_ffi.LibrarySnapshot
import uniffi.rustygrade_ffi.SortOption
import uniffi.rustygrade_ffi.librarySorts

/**
 * The library tab: albums grid or artists list, sort menu, multi-select album removal and
 * scan feedback.
 */
@Composable
fun LibraryScreen() {
    val env = LocalEnv.current
    val snapshot by env.library.library.collectAsStateWithLifecycle()
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val scan by env.library.scan.collectAsStateWithLifecycle()

    // Local override so the chip reacts immediately; the persisted setting is the source of truth otherwise.
    var viewOverride by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(settings?.libraryView) {
        if (settings?.libraryView == viewOverride) viewOverride = null
    }
    val view = viewOverride ?: settings?.libraryView ?: "albums"
    val albumsView = view != "artists"

    // Hoisted at LibraryScreen scope (inside SaveableStateProvider("tab:Library")) so Back from
    // Album/Artist restores the exact offset, while Home tap, view switch, and sort change reset it.
    val albumGridState = rememberLazyGridState()
    val artistListState = rememberLazyListState()

    LaunchedEffect(env.nav.libraryScrollToTopPending) {
        if (env.nav.consumeLibraryScrollToTop()) {
            albumGridState.scrollToItem(0)
            artistListState.scrollToItem(0)
        }
    }
    var lastAlbumsView by rememberSaveable { mutableStateOf(albumsView) }
    LaunchedEffect(albumsView) {
        if (lastAlbumsView != albumsView) {
            lastAlbumsView = albumsView
            albumGridState.scrollToItem(0)
            artistListState.scrollToItem(0)
        }
    }
    var lastSort by rememberSaveable { mutableStateOf(snapshot?.sort) }
    LaunchedEffect(snapshot?.sort) {
        val currentSort = snapshot?.sort ?: return@LaunchedEffect
        val previous = lastSort
        lastSort = currentSort
        if (previous != null && previous != currentSort) {
            albumGridState.scrollToItem(0)
            artistListState.scrollToItem(0)
        }
    }

    var selecting by remember { mutableStateOf(false) }
    var selected by remember { mutableStateOf(setOf<String>()) }
    var confirmDelete by remember { mutableStateOf(false) }

    fun exitSelect() {
        selecting = false
        selected = emptySet()
        confirmDelete = false
    }

    BackHandler(enabled = selecting && !env.nav.playerOpen) { exitSelect() }

    val sorts by produceState<List<SortOption>>(emptyList()) { value = io { librarySorts() } }
    var sortMenu by remember { mutableStateOf(false) }
    val scanningNow = scan is ScanUi.Running

    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = Dimens.HeaderHeight)
                .padding(start = Space.Gutter, end = Space.Xs, top = Space.Compact, bottom = Space.Compact),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            Row(
                Modifier.weight(1f),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.S),
            ) {
                Icon(AppIcons.Album, null, tint = AppColors.Primary, modifier = Modifier.size(Dimens.IconL))
                Column {
                    Text(
                        "Rustygrade",
                        color = AppColors.Text,
                        style = AppType.ScreenTitle,
                        maxLines = 1,
                    )
                    val summary = snapshot
                    if (summary != null) {
                        Text(
                            "${pluralCount(summary.albums.size, "album", "albums")} · " +
                                pluralCount(summary.trackCount, "track", "tracks"),
                            color = AppColors.TextDim,
                            style = AppType.RowMeta,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            IconTap(
                AppIcons.Refresh,
                "Rescan library",
                tint = if (scanningNow) AppColors.TextMute else AppColors.Text,
                iconSize = Dimens.IconM,
                enabled = !scanningNow,
                onClick = { env.scan() },
            )
            Box {
                IconTap(AppIcons.Sort, "Sort", AppColors.Text, iconSize = Dimens.IconM) { sortMenu = true }
                DropdownMenu(
                    expanded = sortMenu,
                    onDismissRequest = { sortMenu = false },
                    shape = AppRadii.menu,
                    containerColor = AppColors.Raised,
                ) {
                    val current = snapshot?.sort
                    sorts.forEach { option ->
                        DropdownMenuItem(
                            text = {
                                Text(
                                    option.label,
                                    color = if (option.key == current) AppColors.Primary else AppColors.Text,
                                    style = if (option.key == current) AppType.LabelBold else AppType.Label,
                                )
                            },
                            onClick = {
                                sortMenu = false
                                env.library.setSort(option.key)
                            },
                        )
                    }
                }
            }
        }

        Row(
            Modifier.fillMaxWidth().padding(horizontal = Space.Gutter, vertical = Space.Hair),
            horizontalArrangement = Arrangement.spacedBy(18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            LibraryViewTab("Albums", albumsView) {
                viewOverride = "albums"
                env.library.setView("albums")
            }
            LibraryViewTab("Artists", !albumsView) {
                viewOverride = "artists"
                if (selecting) exitSelect()
                env.library.setView("artists")
                env.library.retryArtistPictures()
            }
            Spacer(Modifier.weight(1f))
            val snapCount = snapshot
            if (snapCount != null) {
                Text(
                    if (albumsView) pluralCount(snapCount.albums.size, "album", "albums")
                    else pluralCount(snapCount.artists.size, "artist", "artists"),
                    color = AppColors.TextMute,
                    style = AppType.Counter,
                    maxLines = 1,
                )
            }
        }

        ScanStrip(scan) { env.library.cancelScan() }

        Box(Modifier.weight(1f).fillMaxWidth()) {
            val snap = snapshot
            when {
                snap == null -> EmptyMessage("Loading…")
                snap.trackCount == 0u && scan !is ScanUi.Running -> {
                    Column(
                        Modifier.fillMaxSize(),
                        verticalArrangement = Arrangement.Center,
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        EmptyMessage("No music yet")
                        Row(horizontalArrangement = Arrangement.spacedBy(Space.M)) {
                            AppButton("Scan", env.scan, primary = true)
                            AppButton("Add folder", env.addFolder)
                        }
                    }
                }
                albumsView -> AlbumGrid(
                    snap, albumGridState, selecting, selected,
                    onOpen = { env.nav.push(Route.Album(it)) },
                    onToggle = { key -> selected = if (key in selected) selected - key else selected + key },
                    onStartSelect = { key ->
                        selecting = true
                        selected = setOf(key)
                    },
                )
                else -> ArtistList(snap, artistListState) { env.nav.push(Route.Artist(it)) }
            }
        }

        if (selecting) {
            val allKeys = remember(snapshot) { snapshot?.albums?.map { it.key }.orEmpty() }
            SelectionBar(
                count = selected.size,
                onSelectAll = { selected = allKeys.toSet() },
                onCancel = { exitSelect() },
                onDelete = { confirmDelete = true },
            )
        }
    }

    if (confirmDelete && selected.isNotEmpty()) {
        val n = selected.size
        ConfirmDialog(
            message = "Remove $n ${if (n == 1) "album" else "albums"} from the library? The music files are not deleted.",
            confirmLabel = "Delete",
            onConfirm = {
                val keys = selected.toList()
                confirmDelete = false
                env.library.deleteAlbums(keys) { exitSelect() }
            },
            onDismiss = { confirmDelete = false },
        )
    }

    // Albums can vanish (rescan, delete): drop selected keys that no longer exist.
    LaunchedEffect(snapshot) {
        val present = snapshot?.albums?.mapTo(HashSet()) { it.key } ?: return@LaunchedEffect
        if (selected.any { it !in present }) selected = selected.filterTo(HashSet()) { it in present }
    }
}

@Composable
private fun AlbumGrid(
    snap: LibrarySnapshot,
    state: LazyGridState,
    selecting: Boolean,
    selected: Set<String>,
    onOpen: (String) -> Unit,
    onToggle: (String) -> Unit,
    onStartSelect: (String) -> Unit,
) {
    val enter = rememberEnterScope()
    LazyVerticalGrid(
        columns = GridCells.Adaptive(156.dp),
        state = state,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = Space.L, end = Space.L, top = Space.S, bottom = Space.Xl),
        horizontalArrangement = Arrangement.spacedBy(Dimens.RowPadV),
        verticalArrangement = Arrangement.spacedBy(Space.M),
    ) {
        items(snap.albums, key = { it.key }, contentType = { "album" }) { album ->
            AlbumCard(
                album = album,
                selecting = selecting,
                selected = album.key in selected,
                onClick = { if (selecting) onToggle(album.key) else onOpen(album.key) },
                onLongClick = { if (selecting) onToggle(album.key) else onStartSelect(album.key) },
                modifier = Modifier.enterOnce(enter, album.key),
            )
        }
    }
}

@Composable
private fun ArtistList(snap: LibrarySnapshot, state: LazyListState, onOpen: (String) -> Unit) {
    val env = LocalEnv.current
    val artistPictures by env.library.artistPictures.collectAsStateWithLifecycle()
    val enter = rememberEnterScope()
    LaunchedEffect(snap.artists) {
        val visible = state.layoutInfo.visibleItemsInfo.mapNotNull { snap.artists.getOrNull(it.index)?.pictureKey }
        env.library.ensureArtistPictures(snap.artists, visible)
    }
    LaunchedEffect(state, snap.artists) {
        snapshotFlow {
            state.layoutInfo.visibleItemsInfo.mapNotNull { snap.artists.getOrNull(it.index)?.pictureKey }
        }
            .distinctUntilChanged()
            .collectLatest { keys ->
                // A fast scroll would otherwise reprioritize the fetch queue on every frame.
                delay(120)
                if (keys.isNotEmpty()) env.library.prioritizeArtistPictures(keys)
            }
    }
    LazyColumn(modifier = Modifier.fillMaxSize(), state = state, contentPadding = PaddingValues(bottom = Space.Xl)) {
        items(snap.artists, key = { it.name }, contentType = { "artist" }) { artist ->
            ArtistRow(
                artist = artist,
                picturePath = artistPictures[artist.pictureKey],
                onClick = { onOpen(artist.name) },
                modifier = Modifier.enterOnce(enter, artist.name),
            )
        }
    }
}

/** Thin strip under the header showing scan progress, failure or the last scan's result. */
@Composable
private fun ScanStrip(scan: ScanUi, onCancel: () -> Unit) {
    // The result hides itself after a while: LibraryViewModel clears it back to Idle.
    val env = LocalEnv.current
    val dismiss = { env.library.dismissScanResult() }

    when (scan) {
        ScanUi.Idle -> Unit
        is ScanUi.Running -> Column(Modifier.fillMaxWidth().padding(horizontal = Space.L, vertical = Space.Compact)) {
            val phase = scan.phase.replaceFirstChar { it.titlecase() }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    if (scan.total > 0u) "$phase ${scan.scanned}/${scan.total}" else phase,
                    modifier = Modifier.weight(1f),
                    color = AppColors.TextDim,
                    style = AppType.Status,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Box(
                    Modifier
                        .heightIn(min = Dimens.Touch)
                        .clip(AppRadii.control)
                        .clickable(role = Role.Button, onClick = onCancel)
                        .padding(horizontal = Space.M),
                    contentAlignment = Alignment.Center,
                ) {
                    Text("Cancel", color = AppColors.Text, style = AppType.StatusBold)
                }
            }
            if (scan.total > 0u) {
                LinearProgressIndicator(
                    progress = { (scan.scanned.toFloat() / scan.total.toFloat()).coerceIn(0f, 1f) },
                    modifier = Modifier.fillMaxWidth(),
                    color = LocalAccent.current,
                    trackColor = AppColors.Line,
                )
            }
        }
        is ScanUi.Failed -> {
            val shape = AppRadii.card
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = Space.L, vertical = Space.Compact)
                    .clip(shape)
                    .background(AppColors.ErrorContainer, shape)
                    .padding(start = Space.M, end = Space.Xs, top = Space.Hair, bottom = Space.Hair),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.S),
            ) {
                Text(
                    scan.message,
                    modifier = Modifier.weight(1f),
                    color = AppColors.OnErrorContainer,
                    style = AppType.RowMeta,
                )
                IconTap(AppIcons.Close, "Dismiss", AppColors.OnErrorContainer, iconSize = Dimens.IconS) { dismiss() }
            }
        }
        is ScanUi.Done -> {
            val summary = scan.summary
            val parts = buildList {
                if (summary.addedTracks > 0u) add("+${summary.addedTracks} tracks")
                if (summary.newAlbums > 0u) add("+${summary.newAlbums} albums")
                if (summary.updatedTracks > 0u) add("${summary.updatedTracks} updated")
                if (summary.removedTracks > 0u) add("-${summary.removedTracks} removed")
                if (summary.covers > 0u) add("${summary.covers} covers")
            }
            val doneLabel = if (parts.isEmpty()) "Library up to date" else parts.joinToString(" · ")
            val shape = AppRadii.card
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = Space.L, vertical = Space.Compact)
                    .clip(shape)
                    .background(AppColors.ActiveContainer, shape)
                    .padding(start = Space.M, end = Space.Xs, top = Space.Hair, bottom = Space.Hair),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Space.S),
            ) {
                Text(
                    doneLabel,
                    modifier = Modifier.weight(1f),
                    color = AppColors.OnActiveContainer,
                    style = AppType.RowMeta,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                IconTap(AppIcons.Close, "Dismiss", AppColors.OnActiveContainer, iconSize = Dimens.IconS) { dismiss() }
            }
        }
    }
}

/** Borderless view tab: highlighted text and an indicator dot when active. */
@Composable
private fun LibraryViewTab(
    label: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    Row(
        Modifier
            .heightIn(min = Dimens.Touch)
            .pressable(pressedScale = 0.96f, role = Role.Tab, onClick = onClick)
            .padding(vertical = Space.Compact),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.Compact),
    ) {
        if (active) {
            Box(
                Modifier
                    .size(5.dp)
                    .clip(CircleShape)
                    .background(AppColors.Primary),
            )
        }
        Text(
            label,
            color = if (active) AppColors.Primary else AppColors.TextDim,
            style = if (active) AppType.ViewTabActive else AppType.ViewTab,
            maxLines = 1,
        )
    }
}

/** Bottom bar in select mode: count plus Select all / Cancel / Delete. */
@Composable
private fun SelectionBar(count: Int, onSelectAll: () -> Unit, onCancel: () -> Unit, onDelete: () -> Unit) {
    Column(Modifier.fillMaxWidth().background(AppColors.SurfaceDeep)) {
        AppDivider()
        Column(
            Modifier.fillMaxWidth().padding(horizontal = Space.L, vertical = Dimens.RowPadV),
            verticalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            Text("$count selected", color = AppColors.Primary, style = AppType.Button)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S)) {
                AppButton("Select all", onSelectAll, Modifier.weight(1f))
                AppButton("Cancel", onCancel, Modifier.weight(1f))
                AppButton("Delete", onDelete, Modifier.weight(1f), danger = true, enabled = count > 0)
            }
        }
    }
}
