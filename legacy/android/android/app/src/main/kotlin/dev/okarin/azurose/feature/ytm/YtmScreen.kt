package dev.okarin.azurose.feature.ytm

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.azurose.app.LocalEnv
import dev.okarin.azurose.app.Route
import dev.okarin.azurose.app.Tab
import dev.okarin.azurose.ui.components.AppFilterChip
import dev.okarin.azurose.ui.components.DetailActionButtons
import dev.okarin.azurose.ui.components.EmptyMessage
import dev.okarin.azurose.ui.components.HintIconButton
import dev.okarin.azurose.ui.components.ScreenHeader
import dev.okarin.azurose.ui.components.SectionTitle
import dev.okarin.azurose.ui.components.SegmentedOptionsRow
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.theme.Dimens
import dev.okarin.azurose.ui.theme.Space
import uniffi.azurose_ffi.YtmSearchFilterInfo
import uniffi.azurose_ffi.YtmShelfInfo
import uniffi.azurose_ffi.YtmTrackInfo

/**
 * The YouTube Music tab (desktop `features/ytm`): search on top, then Home / Explore / Library.
 * Streams play in the normal queue but are never added to the local library or its statistics
 * other than the listening history.
 */
@Composable
fun YtmScreen() {
    val env = LocalEnv.current
    val vm = env.ytm
    val account by vm.account.collectAsStateWithLifecycle()
    val expired by vm.authExpired.collectAsStateWithLifecycle()
    val section by vm.section.collectAsStateWithLifecycle()
    val search by vm.search.collectAsStateWithLifecycle()
    val webLogin = rememberYtmWebLogin()
    var menuTrack by remember { mutableStateOf<YtmTrackInfo?>(null) }

    LaunchedEffect(section) { vm.ensureSection() }

    Column(Modifier.fillMaxSize().imePadding()) {
        ScreenHeader(
            "YouTube Music",
            status = if (account != null) "Signed in" else null,
            actions = {
                HintIconButton(AppIcons.Refresh, "Reload", onClick = vm::refresh)
                HintIconButton(
                    AppIcons.Person,
                    if (account != null) "YouTube Music account (Settings)" else "Sign in to YouTube Music",
                    onClick = { if (account != null) env.nav.selectTab(Tab.Settings) else webLogin() },
                )
            },
        )
        SearchField(
            query = search.query,
            onQuery = vm::setQuery,
            onSubmit = vm::submitSearch,
            onClear = vm::clearSearch,
        )
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Space.L)) {
            if (expired) {
                item("expired") {
                    YtmBanner(
                        "Your YouTube Music sign-in expired. Sign in again to keep your library and Premium streams.",
                        "Sign in",
                        onAction = webLogin,
                    )
                }
            }
            if (search.submitted.isNotEmpty()) {
                searchResults(search, vm, onTrackMenu = { menuTrack = it })
            } else {
                item("sections") {
                    val options = buildList {
                        add(YtmSection.Home to YtmSection.Home.label)
                        add(YtmSection.Explore to YtmSection.Explore.label)
                        if (account != null) add(YtmSection.Library to YtmSection.Library.label)
                    }
                    SegmentedOptionsRow(
                        options,
                        selected = section,
                        onSelect = vm::selectSection,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = Space.Gutter, vertical = Space.S),
                    )
                }
                if (account == null && !expired) {
                    item("signin") {
                        YtmBanner(
                            "Sign in to get your mixes, library and liked songs. Without it, browsing and playback still work.",
                            "Sign in",
                            onAction = webLogin,
                        )
                    }
                }
                when (section) {
                    YtmSection.Home -> feed(vm.home, onMore = { vm.loadHome(refresh = false) }, onRetry = { vm.loadHome(refresh = true) }, onTrackMenu = { menuTrack = it })
                    YtmSection.Explore -> feed(vm.explore, onMore = { vm.loadExplore(refresh = false) }, onRetry = { vm.loadExplore(refresh = true) }, onTrackMenu = { menuTrack = it })
                    YtmSection.Library -> library(vm, onTrackMenu = { menuTrack = it })
                }
            }
        }
    }
    menuTrack?.let { YtmTrackSheet(it, onDismiss = { menuTrack = null }) }
}

@Composable
private fun SearchField(query: String, onQuery: (String) -> Unit, onSubmit: () -> Unit, onClear: () -> Unit) {
    val focus = LocalFocusManager.current
    OutlinedTextField(
        value = query,
        onValueChange = onQuery,
        modifier = Modifier.fillMaxWidth().padding(horizontal = Space.Gutter, vertical = Space.Xs),
        singleLine = true,
        placeholder = { Text("Search songs, albums, artists") },
        leadingIcon = { Icon(AppIcons.Search, null, modifier = Modifier.size(Dimens.IconMd)) },
        trailingIcon = {
            if (query.isNotEmpty()) {
                HintIconButton(AppIcons.Close, "Clear search", onClick = onClear)
            }
        },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = {
            focus.clearFocus()
            onSubmit()
        }),
        shape = MaterialTheme.shapes.extraLarge,
    )
}

private fun LazyListScope.feed(
    flow: kotlinx.coroutines.flow.StateFlow<Remote<List<YtmShelfInfo>>>,
    onMore: () -> Unit,
    onRetry: () -> Unit,
    onTrackMenu: (YtmTrackInfo) -> Unit,
) {
    item("feed") {
        val state by flow.collectAsStateWithLifecycle()
        Column {
            state.value?.forEach { shelf -> YtmShelf(shelf, onTrackMenu) }
            when {
                state.loading -> YtmLoading()
                state.error != null -> YtmError(state.error!!, onRetry = if (state.value == null) onRetry else onMore)
                state.value?.isEmpty() == true -> EmptyMessage("Nothing to show here yet.")
                state.hasMore -> LaunchedEffect(state.continuation) { onMore() }
            }
        }
    }
}

private fun LazyListScope.library(vm: YtmViewModel, onTrackMenu: (YtmTrackInfo) -> Unit) {
    item("library") {
        val env = LocalEnv.current
        val state by vm.library.collectAsStateWithLifecycle()
        val lib = state.value
        Column {
            if (lib != null) {
                if (lib.playlists.isNotEmpty()) {
                    SectionTitle("Playlists", Modifier.padding(horizontal = Space.Gutter, vertical = Space.S))
                    LazyRow(contentPadding = PaddingValues(horizontal = Space.M), horizontalArrangement = Arrangement.spacedBy(Space.Xs)) {
                        items(lib.playlists, key = { it.browseId }) { PlaylistCard(it) }
                    }
                }
                SectionTitle("Liked songs", Modifier.padding(horizontal = Space.Gutter, vertical = Space.S))
                if (lib.liked.isEmpty()) {
                    EmptyMessage("No liked songs yet.")
                } else {
                    DetailActionButtons(
                        onPlay = { env.playback.playYtm(lib.liked, 0) },
                        onShuffle = { env.playback.playYtm(lib.liked.shuffled(), 0) },
                        modifier = Modifier.padding(vertical = Space.S),
                    )
                    lib.liked.forEachIndexed { i, t ->
                        YtmTrackRow(t, onClick = { env.playback.playYtm(lib.liked, i) }, onMore = { onTrackMenu(t) })
                    }
                }
            }
            when {
                state.loading -> YtmLoading()
                state.error != null -> YtmError(state.error!!, onRetry = { vm.loadLibrary(refresh = lib == null) })
                state.hasMore -> LaunchedEffect(state.continuation) { vm.loadLibrary(refresh = false) }
            }
        }
    }
}

private fun LazyListScope.searchResults(search: YtmSearch, vm: YtmViewModel, onTrackMenu: (YtmTrackInfo) -> Unit) {
    item("filters") {
        LazyRow(
            contentPadding = PaddingValues(horizontal = Space.Gutter),
            horizontalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            items(YtmSearchFilterInfo.entries) { f ->
                AppFilterChip(filterLabel(f), selected = search.filter == f, onClick = { vm.setFilter(f) })
            }
        }
    }
    val r = search.results.value
    if (r != null) {
        when (search.filter) {
            YtmSearchFilterInfo.SONGS -> items(r.tracks.size, key = { i -> "t:${r.tracks[i].videoId}:$i" }) { i ->
                val env = LocalEnv.current
                val t = r.tracks[i]
                // As on desktop: the result list plays from the tapped song.
                YtmTrackRow(t, onClick = { env.playback.playYtm(r.tracks, i) }, onMore = { onTrackMenu(t) })
            }
            YtmSearchFilterInfo.ALBUMS -> items(r.albums, key = { "a:" + it.browseId }) { a ->
                val nav = LocalEnv.current.nav
                YtmCardRow(a.artworkUrl, a.title, listOfNotNull(a.artist.ifBlank { null }, a.year).joinToString(" · "), round = false) {
                    nav.push(Route.YtmCollection(a.browseId))
                }
            }
            YtmSearchFilterInfo.ARTISTS -> items(r.artists, key = { "r:" + it.browseId }) { a ->
                val nav = LocalEnv.current.nav
                YtmCardRow(a.artworkUrl, a.name, a.subtitle, round = true) { nav.push(Route.YtmArtist(a.browseId)) }
            }
            YtmSearchFilterInfo.PLAYLISTS -> items(r.playlists, key = { "p:" + it.browseId }) { p ->
                val nav = LocalEnv.current.nav
                YtmCardRow(p.artworkUrl, p.title, p.subtitle, round = false) { nav.push(Route.YtmCollection(p.browseId)) }
            }
        }
        val empty = when (search.filter) {
            YtmSearchFilterInfo.SONGS -> r.tracks.isEmpty()
            YtmSearchFilterInfo.ALBUMS -> r.albums.isEmpty()
            YtmSearchFilterInfo.ARTISTS -> r.artists.isEmpty()
            YtmSearchFilterInfo.PLAYLISTS -> r.playlists.isEmpty()
        }
        if (empty && !search.results.loading) item("empty") { EmptyMessage("No results for “${search.submitted}”.") }
    }
    item("search-footer") {
        when {
            search.results.loading -> YtmLoading()
            search.results.error != null -> YtmError(search.results.error, onRetry = { if (r == null) vm.submitSearch() else vm.loadMoreSearch() })
            search.results.hasMore -> LaunchedEffect(search.results.continuation) { vm.loadMoreSearch() }
        }
    }
}

private fun filterLabel(f: YtmSearchFilterInfo) = when (f) {
    YtmSearchFilterInfo.SONGS -> "Songs"
    YtmSearchFilterInfo.ALBUMS -> "Albums"
    YtmSearchFilterInfo.ARTISTS -> "Artists"
    YtmSearchFilterInfo.PLAYLISTS -> "Playlists"
}
