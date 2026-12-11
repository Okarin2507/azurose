package dev.okarin.azurose.feature.ytm

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.azurose.app.LocalEnv
import dev.okarin.azurose.app.Route
import dev.okarin.azurose.ui.components.AppOutlinedButton
import dev.okarin.azurose.ui.components.DetailActionButtons
import dev.okarin.azurose.ui.components.ScreenHeader
import dev.okarin.azurose.ui.components.SectionTitle
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.theme.Space
import uniffi.azurose_ffi.YtmAlbumCardInfo
import uniffi.azurose_ffi.YtmTrackInfo

private val HeroSize = 200.dp

/** A YouTube Music album or playlist. */
@Composable
fun YtmCollectionScreen(id: String) {
    val env = LocalEnv.current
    val vm = env.ytm
    val all by vm.collections.collectAsStateWithLifecycle()
    val state = all[id]
    var menuTrack by remember { mutableStateOf<YtmTrackInfo?>(null) }
    LaunchedEffect(id) { vm.openCollection(id) }

    val detail = state?.value
    Column(Modifier.fillMaxSize()) {
        ScreenHeader(detail?.title ?: "", onBack = { env.nav.pop() })
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Space.L)) {
            if (detail != null) {
                item("hero") {
                    Hero(
                        artwork = detail.artworkUrl,
                        title = detail.title,
                        subtitle = detail.subtitle,
                        description = detail.description,
                        round = false,
                        onSubtitle = detail.artistBrowseId?.let { a -> { env.nav.push(Route.YtmArtist(a)) } },
                    )
                }
                item("actions") {
                    val tracks = detail.tracks
                    Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                        DetailActionButtons(
                            onPlay = { env.playback.playYtm(tracks, 0) },
                            onShuffle = { env.playback.playYtm(tracks.shuffled(), 0) },
                            enabled = tracks.isNotEmpty(),
                        )
                        Row(
                            Modifier.fillMaxWidth().padding(horizontal = Space.Gutter),
                            horizontalArrangement = Arrangement.spacedBy(Space.M),
                        ) {
                            AppOutlinedButton(
                                "Play next",
                                onClick = { env.playback.enqueueYtm(tracks, playNext = true) },
                                modifier = Modifier.weight(1f),
                                icon = AppIcons.PlaylistPlay,
                            )
                            AppOutlinedButton(
                                "Add to queue",
                                onClick = { env.playback.enqueueYtm(tracks, playNext = false) },
                                modifier = Modifier.weight(1f),
                                icon = AppIcons.PlaylistAdd,
                            )
                        }
                    }
                }
                itemsIndexed(detail.tracks, key = { i, t -> "${t.videoId}:$i" }) { i, t ->
                    YtmTrackRow(t, onClick = { env.playback.playYtm(detail.tracks, i) }, onMore = { menuTrack = t })
                }
            }
            item("footer") {
                when {
                    state == null || state.loading -> YtmLoading()
                    state.error != null -> YtmError(
                        state.error,
                        onRetry = { if (detail == null) vm.openCollection(id, refresh = true) else vm.loadMoreCollection(id) },
                    )
                    state.hasMore -> LaunchedEffect(state.continuation) { vm.loadMoreCollection(id) }
                }
            }
        }
    }
    menuTrack?.let { YtmTrackSheet(it, onDismiss = { menuTrack = null }) }
}

/** A YouTube Music artist: top songs, albums and singles. */
@Composable
fun YtmArtistScreen(id: String) {
    val env = LocalEnv.current
    val vm = env.ytm
    val all by vm.artists.collectAsStateWithLifecycle()
    val state = all[id]
    var menuTrack by remember { mutableStateOf<YtmTrackInfo?>(null) }
    LaunchedEffect(id) { vm.openArtist(id) }

    val artist = state?.value
    Column(Modifier.fillMaxSize()) {
        ScreenHeader(artist?.name ?: "", onBack = { env.nav.pop() })
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Space.L)) {
            if (artist != null) {
                item("hero") {
                    Hero(artist.artworkUrl, artist.name, artist.subscribers.orEmpty(), artist.description, round = true)
                }
                if (artist.topSongs.isNotEmpty()) {
                    item("actions") {
                        DetailActionButtons(
                            onPlay = { env.playback.playYtm(artist.topSongs, 0) },
                            onShuffle = { env.playback.playYtm(artist.topSongs.shuffled(), 0) },
                        )
                    }
                    item("songs-title") { SectionTitle("Top songs", Modifier.padding(horizontal = Space.Gutter, vertical = Space.S)) }
                    itemsIndexed(artist.topSongs, key = { i, t -> "${t.videoId}:$i" }) { i, t ->
                        YtmTrackRow(t, onClick = { env.playback.playYtm(artist.topSongs, i) }, onMore = { menuTrack = t })
                    }
                }
                albumShelf("albums", "Albums", artist.albums)
                albumShelf("singles", "Singles & EPs", artist.singles)
            }
            item("footer") {
                when {
                    state == null || state.loading -> YtmLoading()
                    state.error != null -> YtmError(state.error, onRetry = { vm.openArtist(id, refresh = true) })
                }
            }
        }
    }
    menuTrack?.let { YtmTrackSheet(it, onDismiss = { menuTrack = null }) }
}

private fun androidx.compose.foundation.lazy.LazyListScope.albumShelf(key: String, title: String, albums: List<YtmAlbumCardInfo>) {
    if (albums.isEmpty()) return
    item(key) {
        Column {
            SectionTitle(title, Modifier.padding(horizontal = Space.Gutter, vertical = Space.S))
            LazyRow(contentPadding = PaddingValues(horizontal = Space.M), horizontalArrangement = Arrangement.spacedBy(Space.Xs)) {
                items(albums, key = { it.browseId }) { AlbumCard(it) }
            }
        }
    }
}

@Composable
private fun Hero(
    artwork: String?,
    title: String,
    subtitle: String,
    description: String,
    round: Boolean,
    onSubtitle: (() -> Unit)? = null,
) {
    var expanded by remember { mutableStateOf(false) }
    Column(
        Modifier.fillMaxWidth().padding(horizontal = Space.Gutter, vertical = Space.M),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Space.S),
    ) {
        RemoteCover(artwork, size = HeroSize, shape = if (round) CircleShape else MaterialTheme.shapes.large)
        Text(title, style = MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
        if (subtitle.isNotBlank()) {
            Text(
                subtitle,
                style = MaterialTheme.typography.bodyMedium,
                color = if (onSubtitle != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = if (onSubtitle != null) Modifier.clickable(onClick = onSubtitle) else Modifier,
            )
        }
        if (description.isNotBlank()) {
            Text(
                description,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = if (expanded) Int.MAX_VALUE else 3,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.clickable { expanded = !expanded },
            )
        }
    }
}
