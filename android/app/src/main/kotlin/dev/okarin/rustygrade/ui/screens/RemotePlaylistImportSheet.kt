package dev.okarin.rustygrade.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.RemoteImportUi
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.Divider
import dev.okarin.rustygrade.ui.components.Kicker
import dev.okarin.rustygrade.ui.components.OrbitButton
import dev.okarin.rustygrade.ui.components.OrbitTextField
import dev.okarin.rustygrade.ui.components.stableKeys
import dev.okarin.rustygrade.ui.icons.OrbitIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.hud
import dev.okarin.rustygrade.ui.theme.withAlpha
import uniffi.rustygrade_ffi.RemotePlaylistSourceDto

/** How many matched / unmatched entries the ready-state preview lists. */
private const val MATCHED_PREVIEW = 120
private const val UNMATCHED_PREVIEW = 60

/**
 * Imports a public Spotify or YouTube / YouTube Music playlist: paste its URL, FETCH matches it
 * against the local library, then review the match report and import it as a custom playlist.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun RemotePlaylistImportSheet(onDismiss: () -> Unit) {
    val env = LocalEnv.current
    val state by env.collections.remoteImport.collectAsStateWithLifecycle()
    var url by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf("") }
    var showUnmatched by remember { mutableStateOf(false) }
    val fetching = state is RemoteImportUi.Fetching

    LaunchedEffect(state) {
        showUnmatched = false
        val ready = state as? RemoteImportUi.Ready ?: return@LaunchedEffect
        name = ready.suggestedName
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
                .fillMaxHeight(0.94f)
                .navigationBarsPadding()
                .padding(horizontal = Space.Gutter)
                .padding(bottom = Space.L),
            verticalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            Kicker("SPOTIFY / YOUTUBE MUSIC")
            Text(
                "Import a public playlist. Tracks are matched against your local library; nothing is downloaded.",
                color = Orbit.TextDim,
                style = OrbitType.RowMeta,
            )
            OrbitTextField(
                value = url,
                onValueChange = { url = it },
                modifier = Modifier.fillMaxWidth(),
                placeholder = "PUBLIC PLAYLIST URL",
            )
            OrbitButton(
                if (fetching) "FETCHING…" else "FETCH",
                onClick = { env.collections.fetchRemotePlaylist(url) },
                modifier = Modifier.fillMaxWidth(),
                icon = OrbitIcons.Download,
                primary = true,
                enabled = !fetching && url.isNotBlank(),
            )
            when (val s = state) {
                RemoteImportUi.Idle -> Text(
                    "Paste a Spotify or YouTube / YouTube Music playlist link and tap FETCH.",
                    color = Orbit.TextMute,
                    style = OrbitType.RowMeta,
                )
                is RemoteImportUi.Fetching -> Text(
                    hud("FETCHING AND MATCHING TRACKS…"),
                    color = Orbit.Gold,
                    style = OrbitType.Hud,
                )
                is RemoteImportUi.Failed -> IoStatusBanner(
                    message = s.message,
                    accent = Orbit.Danger,
                    onDismiss = null,
                )
                is RemoteImportUi.Ready -> {
                    val matched = s.report.matched
                    val unmatched = s.report.unmatched
                    Divider()
                    Text(
                        hud("${matched.size}/${s.totalTracks} TRACKS MATCHED"),
                        color = Orbit.Teal,
                        style = OrbitType.Button,
                    )
                    if (s.source == RemotePlaylistSourceDto.SPOTIFY) {
                        Text(
                            "Spotify public embeds only list the first 100 tracks of a playlist; longer playlists import partially.",
                            color = Orbit.Gold,
                            style = OrbitType.RowMeta,
                        )
                    }
                    OrbitTextField(
                        value = name,
                        onValueChange = { name = it },
                        modifier = Modifier.fillMaxWidth(),
                        placeholder = "PLAYLIST NAME",
                    )
                    if (unmatched.isNotEmpty()) {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .pressable(pressedScale = 0.985f) { showUnmatched = !showUnmatched }
                                .padding(vertical = Space.Xs),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Space.S),
                        ) {
                            Text(
                                hud(
                                    if (showUnmatched) "HIDE ${unmatched.size} UNMATCHED" else "SHOW ${unmatched.size} UNMATCHED",
                                ),
                                modifier = Modifier.weight(1f),
                                color = Orbit.Gold,
                                style = OrbitType.Hud,
                            )
                            Icon(
                                OrbitIcons.Chevrondown,
                                null,
                                tint = Orbit.Gold,
                                modifier = Modifier.size(Dimens.IconS),
                            )
                        }
                    }
                    val matchedPreview = matched.take(MATCHED_PREVIEW)
                    val matchedKeys = remember(matched) {
                        stableKeys(matched.map { "m:${it.localTrackId}:${it.remoteTitle}" })
                    }
                    val unmatchedPreview = unmatched.take(UNMATCHED_PREVIEW)
                    val unmatchedKeys = remember(unmatched) {
                        stableKeys(unmatched.map { "u:${it.artist}:${it.title}" })
                    }
                    LazyColumn(Modifier.fillMaxWidth().weight(1f)) {
                        itemsIndexed(matchedPreview, key = { i, _ -> matchedKeys[i] }, contentType = { _, _ -> "matched" }) { _, track ->
                            Row(
                                Modifier.fillMaxWidth().padding(vertical = Space.Xs),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(Space.S),
                            ) {
                                Icon(OrbitIcons.Check, null, tint = Orbit.Teal, modifier = Modifier.size(Dimens.IconS))
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        track.localTitle,
                                        color = Orbit.Text,
                                        style = OrbitType.RowTitle,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        track.localArtist,
                                        color = Orbit.TextDim,
                                        style = OrbitType.RowMeta,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                        if (matched.size > MATCHED_PREVIEW) {
                            item(key = "matched-more", contentType = "hint") {
                                Text(
                                    hud("+ ${matched.size - MATCHED_PREVIEW} MORE MATCHED TRACKS"),
                                    modifier = Modifier.padding(vertical = Space.S),
                                    color = Orbit.TextMute,
                                    style = OrbitType.Hud,
                                )
                            }
                        }
                        if (showUnmatched && unmatched.isNotEmpty()) {
                            item(key = "unmatched-title", contentType = "section") {
                                Text(
                                    hud("UNMATCHED"),
                                    modifier = Modifier.padding(top = Space.S, bottom = Space.Xs),
                                    color = Orbit.TextDim,
                                    style = OrbitType.Kicker,
                                )
                            }
                            itemsIndexed(unmatchedPreview, key = { i, _ -> unmatchedKeys[i] }, contentType = { _, _ -> "unmatched" }) { _, track ->
                                Column(Modifier.fillMaxWidth().padding(vertical = Space.Xs)) {
                                    Text(
                                        track.title,
                                        color = Orbit.TextMute,
                                        style = OrbitType.RowTitle,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        track.artist,
                                        color = Orbit.TextMute.withAlpha(Alpha.Muted),
                                        style = OrbitType.RowMeta,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                            if (unmatched.size > UNMATCHED_PREVIEW) {
                                item(key = "unmatched-more", contentType = "hint") {
                                    Text(
                                        hud("+ ${unmatched.size - UNMATCHED_PREVIEW} MORE UNMATCHED TRACKS"),
                                        modifier = Modifier.padding(vertical = Space.S),
                                        color = Orbit.TextMute,
                                        style = OrbitType.Hud,
                                    )
                                }
                            }
                        }
                    }
                    OrbitButton(
                        "IMPORT",
                        onClick = {
                            env.collections.commitRemoteImport(name)
                            onDismiss()
                        },
                        modifier = Modifier.fillMaxWidth(),
                        primary = true,
                        icon = OrbitIcons.Plus,
                        enabled = name.isNotBlank() && matched.isNotEmpty(),
                    )
                }
            }
        }
    }
}
