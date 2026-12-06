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
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.RemoteImportUi
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.AppButton
import dev.okarin.rustygrade.ui.components.AppDivider
import dev.okarin.rustygrade.ui.components.AppTextField
import dev.okarin.rustygrade.ui.components.SectionTitle
import dev.okarin.rustygrade.ui.components.stableKeys
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space
import uniffi.rustygrade_ffi.RemotePlaylistSourceDto

/** How many matched / unmatched entries the ready-state preview lists. */
private const val MATCHED_PREVIEW = 120
private const val UNMATCHED_PREVIEW = 60

/**
 * Imports a public Spotify or YouTube / YouTube Music playlist: paste its URL, Fetch matches it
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
        shape = AppRadii.sheet,
        containerColor = AppColors.SurfaceDeep,
        contentColor = AppColors.Text,
        dragHandle = { BottomSheetDefaults.DragHandle(color = AppColors.Line) },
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
            SectionTitle("Spotify / YouTube Music")
            Text(
                "Import a public playlist. Tracks are matched against your local library; nothing is downloaded.",
                color = AppColors.TextDim,
                style = AppType.RowMeta,
            )
            AppTextField(
                value = url,
                onValueChange = { url = it },
                modifier = Modifier.fillMaxWidth(),
                placeholder = "Public playlist URL",
            )
            AppButton(
                if (fetching) "Fetching…" else "Fetch",
                onClick = { env.collections.fetchRemotePlaylist(url) },
                modifier = Modifier.fillMaxWidth(),
                icon = AppIcons.Download,
                primary = true,
                enabled = !fetching && url.isNotBlank(),
            )
            when (val s = state) {
                RemoteImportUi.Idle -> Text(
                    "Paste a Spotify or YouTube / YouTube Music playlist link and tap Fetch.",
                    color = AppColors.TextMute,
                    style = AppType.RowMeta,
                )
                is RemoteImportUi.Fetching -> Text(
                    "Fetching and matching tracks…",
                    color = AppColors.Primary,
                    style = AppType.Body,
                )
                is RemoteImportUi.Failed -> IoStatusBanner(
                    message = s.message,
                    accent = AppColors.Error,
                    onDismiss = null,
                    danger = true,
                )
                is RemoteImportUi.Ready -> {
                    val matched = s.report.matched
                    val unmatched = s.report.unmatched
                    AppDivider()
                    Text(
                        "${matched.size}/${s.totalTracks} tracks matched",
                        color = AppColors.Positive,
                        style = AppType.RowTitle,
                    )
                    if (s.source == RemotePlaylistSourceDto.SPOTIFY) {
                        Text(
                            "Spotify public embeds only list the first 100 tracks of a playlist; longer playlists import partially.",
                            color = AppColors.Warm,
                            style = AppType.RowMeta,
                        )
                    }
                    AppTextField(
                        value = name,
                        onValueChange = { name = it },
                        modifier = Modifier.fillMaxWidth(),
                        placeholder = "Playlist name",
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
                                if (showUnmatched) "Hide ${unmatched.size} unmatched" else "Show ${unmatched.size} unmatched",
                                modifier = Modifier.weight(1f),
                                color = AppColors.Primary,
                                style = AppType.Body,
                            )
                            Icon(
                                AppIcons.ExpandMore,
                                null,
                                tint = AppColors.Primary,
                                modifier = Modifier
                                    .size(Dimens.IconS)
                                    .graphicsLayer { rotationZ = if (showUnmatched) 180f else 0f },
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
                                Icon(AppIcons.Check, null, tint = AppColors.Positive, modifier = Modifier.size(Dimens.IconS))
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        track.localTitle,
                                        color = AppColors.Text,
                                        style = AppType.RowTitle,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        track.localArtist,
                                        color = AppColors.TextDim,
                                        style = AppType.RowMeta,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                        if (matched.size > MATCHED_PREVIEW) {
                            item(key = "matched-more", contentType = "hint") {
                                Text(
                                    "+ ${matched.size - MATCHED_PREVIEW} more matched tracks",
                                    modifier = Modifier.padding(vertical = Space.S),
                                    color = AppColors.TextMute,
                                    style = AppType.Body,
                                )
                            }
                        }
                        if (showUnmatched && unmatched.isNotEmpty()) {
                            item(key = "unmatched-title", contentType = "section") {
                                SectionTitle(
                                    "Unmatched",
                                    Modifier.padding(top = Space.S, bottom = Space.Xs),
                                )
                            }
                            itemsIndexed(unmatchedPreview, key = { i, _ -> unmatchedKeys[i] }, contentType = { _, _ -> "unmatched" }) { _, track ->
                                Column(Modifier.fillMaxWidth().padding(vertical = Space.Xs)) {
                                    Text(
                                        track.title,
                                        color = AppColors.TextMute,
                                        style = AppType.RowTitle,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        track.artist,
                                        color = AppColors.TextDim,
                                        style = AppType.RowMeta,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                            if (unmatched.size > UNMATCHED_PREVIEW) {
                                item(key = "unmatched-more", contentType = "hint") {
                                    Text(
                                        "+ ${unmatched.size - UNMATCHED_PREVIEW} more unmatched tracks",
                                        modifier = Modifier.padding(vertical = Space.S),
                                        color = AppColors.TextMute,
                                        style = AppType.Body,
                                    )
                                }
                            }
                        }
                    }
                    AppButton(
                        "Import",
                        onClick = {
                            env.collections.commitRemoteImport(name)
                            onDismiss()
                        },
                        modifier = Modifier.fillMaxWidth(),
                        primary = true,
                        icon = AppIcons.Add,
                        enabled = name.isNotBlank() && matched.isNotEmpty(),
                    )
                }
            }
        }
    }
}
