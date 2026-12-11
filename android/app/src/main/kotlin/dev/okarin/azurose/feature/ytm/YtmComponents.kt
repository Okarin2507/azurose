package dev.okarin.azurose.feature.ytm

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.okarin.azurose.ui.components.HintIconButton
import dev.okarin.azurose.app.LocalEnv
import dev.okarin.azurose.app.Route
import dev.okarin.azurose.ui.components.AppOutlinedButton
import dev.okarin.azurose.ui.components.LocalNowPlayingId
import dev.okarin.azurose.ui.components.SectionTitle
import dev.okarin.azurose.ui.components.formatDuration
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.theme.Dimens
import dev.okarin.azurose.ui.theme.Space
import dev.okarin.azurose.ui.theme.tabular
import uniffi.azurose_ffi.YtmAlbumCardInfo
import uniffi.azurose_ffi.YtmArtistCardInfo
import uniffi.azurose_ffi.YtmPlaylistCardInfo
import uniffi.azurose_ffi.YtmShelfInfo
import uniffi.azurose_ffi.YtmShelfItemInfo
import uniffi.azurose_ffi.YtmTrackInfo

/** Queue id of a YouTube Music track (`ytm:<videoId>`), as the Rust core names it. */
fun YtmTrackInfo.queueId(): String = "ytm:$videoId"

/** Artwork from an https URL (already validated by the Rust parser), or an album glyph. */
@Composable
fun RemoteCover(
    url: String?,
    modifier: Modifier = Modifier,
    size: Dp? = null,
    shape: Shape = MaterialTheme.shapes.small,
) {
    val scheme = MaterialTheme.colorScheme
    val base = (if (size != null) modifier.size(size) else modifier)
        .clip(shape)
        .background(scheme.surfaceContainerHighest, shape)
    if (url == null) {
        Box(base, contentAlignment = Alignment.Center) {
            Icon(AppIcons.Album, null, tint = scheme.onSurfaceVariant, modifier = Modifier.fillMaxSize(0.4f))
        }
    } else {
        AsyncImage(url, null, base, contentScale = ContentScale.Crop)
    }
}

/** A YouTube Music track in a list: cover, title, artist · album, duration and a menu button. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun YtmTrackRow(
    track: YtmTrackInfo,
    onClick: () -> Unit,
    onMore: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    val isCurrent = LocalNowPlayingId.current == track.queueId()
    val subtitle = remember(track.artist, track.album) {
        listOf(track.artist, track.album).filter { it.isNotBlank() }.joinToString(" · ")
    }
    val rowShape = MaterialTheme.shapes.medium
    Column(modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 64.dp)
                .padding(horizontal = if (isCurrent) Space.S else 0.dp)
                .clip(rowShape)
                .then(if (isCurrent) Modifier.background(scheme.secondaryContainer, rowShape) else Modifier)
                // Long-press opens the same menu as the ⋮ button.
                .combinedClickable(role = Role.Button, onClick = onClick, onLongClick = onMore, onLongClickLabel = "More actions")
                .padding(start = if (isCurrent) Space.S else Space.Gutter, end = Space.S, top = Space.S, bottom = Space.S),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Space.M),
        ) {
            RemoteCover(track.artworkUrl, size = Dimens.ThumbSm)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Xxs)) {
                Text(
                    track.title,
                    color = if (isCurrent) scheme.onSecondaryContainer else scheme.onSurface,
                    style = MaterialTheme.typography.bodyLarge.copy(
                        fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium,
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    subtitle,
                    color = scheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (track.durationSecs > 0) {
                Text(
                    formatDuration(track.durationSecs),
                    color = scheme.onSurfaceVariant,
                    style = MaterialTheme.typography.labelMedium.tabular(),
                    maxLines = 1,
                )
            }
            HintIconButton(AppIcons.MoreVert, "More", onClick = onMore, modifier = Modifier.size(Dimens.Touch))
        }
        HorizontalDivider(Modifier.padding(horizontal = Space.Gutter), thickness = Dimens.Stroke, color = scheme.outlineVariant)
    }
}

private val CardWidth = 148.dp

/** One card of a shelf: square cover (round for artists), title and a subtitle line. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ShelfCard(
    artwork: String?,
    title: String,
    subtitle: String,
    round: Boolean,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null,
) {
    Column(
        Modifier
            .width(CardWidth)
            .clip(MaterialTheme.shapes.medium)
            .combinedClickable(role = Role.Button, onClick = onClick, onLongClick = onLongClick)
            .padding(Space.Xs),
        verticalArrangement = Arrangement.spacedBy(Space.Xs),
    ) {
        RemoteCover(
            artwork,
            size = CardWidth - Space.S,
            shape = if (round) CircleShape else MaterialTheme.shapes.medium,
        )
        Text(
            title,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        if (subtitle.isNotBlank()) {
            Text(
                subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/**
 * A titled horizontal shelf (Home / Explore / artist pages). Tapping a song plays the shelf's
 * songs from it; long-press opens its menu.
 */
@Composable
fun YtmShelf(shelf: YtmShelfInfo, onTrackMenu: (YtmTrackInfo) -> Unit) {
    val env = LocalEnv.current
    val tracks = remember(shelf) {
        shelf.items.mapNotNull { (it as? YtmShelfItemInfo.Track)?.track }
    }
    Column(Modifier.fillMaxWidth().padding(vertical = Space.S)) {
        if (shelf.title.isNotBlank()) {
            SectionTitle(shelf.title, Modifier.padding(horizontal = Space.Gutter, vertical = Space.S))
        }
        LazyRow(
            contentPadding = PaddingValues(horizontal = Space.M),
            horizontalArrangement = Arrangement.spacedBy(Space.Xs),
        ) {
            items(shelf.items) { item ->
                when (item) {
                    is YtmShelfItemInfo.Track -> {
                        val t = item.track
                        ShelfCard(
                            t.artworkUrl, t.title, t.artist, round = false,
                            onClick = { env.playback.playYtm(tracks, tracks.indexOf(t).coerceAtLeast(0)) },
                            onLongClick = { onTrackMenu(t) },
                        )
                    }
                    is YtmShelfItemInfo.Album -> AlbumCard(item.album)
                    is YtmShelfItemInfo.Artist -> ArtistCard(item.artist)
                    is YtmShelfItemInfo.Playlist -> PlaylistCard(item.playlist)
                }
            }
        }
    }
}

@Composable
fun AlbumCard(a: YtmAlbumCardInfo) {
    val nav = LocalEnv.current.nav
    ShelfCard(
        a.artworkUrl, a.title, listOfNotNull(a.artist.takeIf { it.isNotBlank() }, a.year).joinToString(" · "),
        round = false,
        onClick = { nav.push(Route.YtmCollection(a.browseId)) },
    )
}

@Composable
fun ArtistCard(a: YtmArtistCardInfo) {
    val nav = LocalEnv.current.nav
    ShelfCard(a.artworkUrl, a.name, a.subtitle, round = true, onClick = { nav.push(Route.YtmArtist(a.browseId)) })
}

@Composable
fun PlaylistCard(p: YtmPlaylistCardInfo) {
    val nav = LocalEnv.current.nav
    ShelfCard(p.artworkUrl, p.title, p.subtitle, round = false, onClick = { nav.push(Route.YtmCollection(p.browseId)) })
}

/** A list row for an album / artist / playlist result (search, library). */
@Composable
fun YtmCardRow(artwork: String?, title: String, subtitle: String, round: Boolean, onClick: () -> Unit) {
    ListItem(
        headlineContent = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        supportingContent = {
            if (subtitle.isNotBlank()) Text(subtitle, maxLines = 1, overflow = TextOverflow.Ellipsis)
        },
        leadingContent = {
            RemoteCover(artwork, size = Dimens.ThumbSm, shape = if (round) CircleShape else MaterialTheme.shapes.small)
        },
        trailingContent = { Icon(AppIcons.ChevronRight, null, modifier = Modifier.size(Dimens.IconMd)) },
        colors = ListItemDefaults.colors(containerColor = MaterialTheme.colorScheme.surface),
        modifier = Modifier.clickable(role = Role.Button, onClick = onClick),
    )
}

/** Error text with a Retry button. */
@Composable
fun YtmError(message: String, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    Column(
        modifier.fillMaxWidth().padding(Space.Xxl),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Space.M),
    ) {
        Text(
            message,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            style = MaterialTheme.typography.bodyMedium,
        )
        AppOutlinedButton("Retry", onClick = onRetry, icon = AppIcons.Refresh)
    }
}

/** A centred loading indicator for a page or a "load more" footer. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun YtmLoading(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().padding(Space.Xxl), contentAlignment = Alignment.Center) {
        LoadingIndicator()
    }
}

/**
 * Actions for one YouTube Music track (⋮ or long-press): play next, add to queue, start radio,
 * go to artist / album. Library-only actions (favorite, playlists, tags) do not apply to streams.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun YtmTrackSheet(track: YtmTrackInfo, onDismiss: () -> Unit) {
    val env = LocalEnv.current
    ModalBottomSheet(onDismissRequest = onDismiss) {
        ListItem(
            headlineContent = { Text(track.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
            supportingContent = { Text(track.artist, maxLines = 1, overflow = TextOverflow.Ellipsis) },
            leadingContent = { RemoteCover(track.artworkUrl, size = Dimens.ThumbSm) },
        )
        HorizontalDivider()
        SheetAction(AppIcons.PlaylistPlay, "Play next", "Right after the current track") {
            env.playback.enqueueYtm(listOf(track), playNext = true)
            onDismiss()
        }
        SheetAction(AppIcons.PlaylistAdd, "Add to queue", "At the end of the queue") {
            env.playback.enqueueYtm(listOf(track), playNext = false)
            onDismiss()
        }
        SheetAction(AppIcons.Music, "Start radio", "Play this track, then similar ones") {
            env.playback.playYtmRadio(track)
            onDismiss()
        }
        track.artistBrowseId?.let { id ->
            SheetAction(AppIcons.Person, "Go to artist", track.artist) {
                onDismiss()
                env.nav.playerOpen = false
                env.nav.push(Route.YtmArtist(id))
            }
        }
        track.albumBrowseId?.let { id ->
            SheetAction(AppIcons.Album, "Go to album", track.album) {
                onDismiss()
                env.nav.playerOpen = false
                env.nav.push(Route.YtmCollection(id))
            }
        }
        Box(Modifier.padding(bottom = Space.L))
    }
}

@Composable
private fun SheetAction(icon: ImageVector, label: String, hint: String, onClick: () -> Unit) {
    ListItem(
        headlineContent = { Text(label) },
        supportingContent = { if (hint.isNotBlank()) Text(hint, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        leadingContent = { Icon(icon, null, modifier = Modifier.size(Dimens.IconMd)) },
        colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
        modifier = Modifier.clickable(role = Role.Button, onClick = onClick),
    )
}

/** A thin outlined banner (sign-in prompts, notices) with an optional action. */
@Composable
fun YtmBanner(text: String, action: String?, onAction: () -> Unit, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    Row(
        modifier
            .fillMaxWidth()
            .padding(horizontal = Space.Gutter, vertical = Space.S)
            .clip(MaterialTheme.shapes.medium)
            .border(BorderStroke(Dimens.Stroke, scheme.outlineVariant), MaterialTheme.shapes.medium)
            .background(scheme.surfaceContainerLow)
            .padding(Space.M),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.M),
    ) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = scheme.onSurfaceVariant)
        if (action != null) AppOutlinedButton(action, onClick = onAction)
    }
}
