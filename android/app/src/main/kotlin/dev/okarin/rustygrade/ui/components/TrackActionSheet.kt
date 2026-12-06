package dev.okarin.rustygrade.ui.components

import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.nav.Route
import dev.okarin.rustygrade.ui.nav.TagTarget
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space
import kotlinx.coroutines.launch
import uniffi.rustygrade_ffi.TrackInfo

/** One row of an action sheet. */
data class SheetAction(
    val label: String,
    val icon: ImageVector,
    val enabled: Boolean = true,
    val danger: Boolean = false,
    val onClick: () -> Unit,
)

/**
 * The `⋮` menu of a track: Play next, Add to queue, Favorite, Add to playlist, Edit tags, plus the
 * caller's [extraActions] (e.g. Remove from playlist).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrackActionSheet(track: TrackInfo, onDismiss: () -> Unit, extraActions: List<SheetAction> = emptyList()) {
    val env = LocalEnv.current
    val context = LocalContext.current
    var picking by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val likedState = LocalLikedIds.current
    val isLiked by remember(track.id, likedState) { derivedStateOf { track.id in likedState.value } }

    fun say(text: String) = Toast.makeText(context, text, Toast.LENGTH_SHORT).show()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        shape = AppRadii.sheet,
        containerColor = AppColors.SurfaceDeep,
        contentColor = AppColors.Text,
        dragHandle = { BottomSheetDefaults.DragHandle(color = AppColors.Line) },
    ) {
        Column(Modifier.navigationBarsPadding().padding(bottom = Space.M)) {
            Row(
                Modifier.padding(horizontal = Space.Gutter, vertical = Dimens.RowPadV),
                horizontalArrangement = Arrangement.spacedBy(Space.M),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Cover(track.thumbPath, size = Dimens.SheetCover)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                    Text(
                        track.title,
                        color = AppColors.Text,
                        style = AppType.RowTitle,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        "${track.artist} · ${track.album}",
                        color = AppColors.TextDim,
                        style = AppType.RowMeta,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            AppDivider()
            if (picking) {
                PlaylistPicker(track, onDone = { name ->
                    say("Added to $name")
                    onDismiss()
                })
            } else {
                val actions = listOfNotNull(
                    SheetAction("Play next", AppIcons.PlaylistPlay) {
                        env.playback.playNext(listOf(track.id)); say("Plays next"); onDismiss()
                    },
                    SheetAction("Add to queue", AppIcons.QueueMusic) {
                        env.playback.enqueue(listOf(track.id)); say("Added to queue"); onDismiss()
                    },
                    SheetAction(
                        if (isLiked) "Remove from favorites" else "Favorite",
                        if (isLiked) AppIcons.Favorite else AppIcons.FavoriteBorder,
                    ) {
                        env.collections.toggleLiked(track.id); onDismiss()
                    },
                    SheetAction("Add to playlist", AppIcons.Add) { picking = true },
                    if (track.album.isNotBlank()) {
                        SheetAction("Go to album", AppIcons.Album) {
                            env.nav.playerOpen = false
                            env.nav.push(Route.Album(track.album))
                            onDismiss()
                        }
                    } else null,
                    if (track.artist.isNotBlank()) {
                        SheetAction("Go to artist", AppIcons.Person) {
                            scope.launch {
                                val link = runCatching { env.library.resolveArtistForTrack(track.id) }.getOrNull()
                                if (link != null) {
                                    env.nav.playerOpen = false
                                    env.nav.push(Route.Artist(link.name))
                                    onDismiss()
                                } else {
                                    say("No artist page for this track")
                                }
                            }
                        }
                    } else null,
                    SheetAction("Edit tags", AppIcons.Edit) {
                        env.nav.playerOpen = false // the editor is a screen under the full-screen player
                        env.nav.push(Route.TagEditor(TagTarget.Track(track.id)))
                        onDismiss()
                    },
                ) + extraActions
                // Scrolls on its own: in landscape the sheet is shorter than its actions.
                Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                    actions.forEach { ActionRow(it) }
                }
            }
        }
    }
}

@Composable
fun ActionRow(action: SheetAction) {
    val tint = when {
        !action.enabled -> AppColors.TextMute
        action.danger -> AppColors.Error
        else -> AppColors.Text
    }
    Row(
        Modifier.fillMaxWidth()
            .clip(AppRadii.row)
            .pressable(enabled = action.enabled, pressedScale = 0.985f, onClick = action.onClick)
            .padding(horizontal = Space.Gutter, vertical = Dimens.RowGap),
        horizontalArrangement = Arrangement.spacedBy(Dimens.RowGap),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(action.icon, null, tint = tint, modifier = Modifier.size(Dimens.IconMd))
        Text(
            action.label,
            color = tint,
            style = AppType.Button,
        )
    }
}

/** Pick an existing playlist, or create one on the spot, and add [track] (or [trackIds]) to it. */
@Composable
fun PlaylistPicker(track: TrackInfo, onDone: (String) -> Unit) = PlaylistPicker(listOf(track.id), onDone)

@Composable
fun PlaylistPicker(trackIds: List<String>, onDone: (playlistName: String) -> Unit) {
    val env = LocalEnv.current
    val snapshot by env.collections.collections.collectAsStateWithLifecycle()
    var name by remember { mutableStateOf("") }

    Column {
        AppTextField(
            value = name,
            onValueChange = { name = it },
            modifier = Modifier.fillMaxWidth().padding(horizontal = Space.Gutter, vertical = Dimens.RowPadV),
            placeholder = "New playlist name",
        )
        ActionRow(SheetAction("Create and add", AppIcons.Add, enabled = name.isNotBlank()) {
            val n = name.trim()
            env.collections.createPlaylist(n) { created ->
                env.collections.addToPlaylist(created.id, trackIds) { onDone(created.name) }
            }
        })
        LazyColumn {
            items(snapshot?.playlists.orEmpty(), key = { it.id }, contentType = { "playlist" }) { p ->
                val count = p.trackIds.size
                val contains = trackIds.isNotEmpty() && trackIds.all { it in p.trackIds }
                val rowShape = AppRadii.row
                Row(
                    Modifier
                        .fillMaxWidth()
                        .then(
                            if (contains) {
                                Modifier
                                    .padding(horizontal = Space.S, vertical = Space.Hair)
                                    .clip(rowShape)
                                    .background(AppColors.ActiveContainer, rowShape)
                            } else {
                                Modifier.clip(rowShape)
                            },
                        )
                        .pressable(pressedScale = 0.985f) {
                            env.collections.addToPlaylist(p.id, trackIds) { onDone(p.name) }
                        }
                        .padding(horizontal = Space.Gutter, vertical = Space.M),
                    horizontalArrangement = Arrangement.spacedBy(Dimens.RowGap),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Cover(p.coverPath, size = 36.dp)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                        Text(
                            p.name,
                            color = if (contains) AppColors.OnActiveContainer else AppColors.Text,
                            style = AppType.RowTitle,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            pluralCount(count, "track", "tracks"),
                            color = if (contains) AppColors.OnActiveContainer else AppColors.TextDim,
                            style = AppType.Badge,
                        )
                    }
                    if (contains) {
                        Icon(AppIcons.Check, "Already in playlist", tint = AppColors.OnActiveContainer, modifier = Modifier.size(Dimens.IconMd))
                    }
                }
            }
        }
    }
}
