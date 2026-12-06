package dev.okarin.rustygrade.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.AppDivider
import dev.okarin.rustygrade.ui.components.ArtistAvatar
import dev.okarin.rustygrade.ui.components.Cover
import dev.okarin.rustygrade.ui.components.EmptyMessage
import dev.okarin.rustygrade.ui.components.IconTap
import dev.okarin.rustygrade.ui.components.QualityPill
import dev.okarin.rustygrade.ui.components.ScreenHeader
import dev.okarin.rustygrade.ui.components.SectionTitle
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
import dev.okarin.rustygrade.ui.theme.Space
import kotlinx.coroutines.launch
import uniffi.rustygrade_ffi.ArtistDetail

/**
 * Artist page: the shared [DetailHero] (portrait or generic person glyph, name, totals), Play all /
 * Shuffle over every track, and one row per album (newest first, as delivered by the engine).
 */
@Composable
fun ArtistDetailScreen(name: String) {
    val env = LocalEnv.current
    val scope = rememberCoroutineScope()
    val revision by env.library.libraryRevision.collectAsStateWithLifecycle()
    val enter = rememberEnterScope()
    val load by produceState<DetailLoad<ArtistDetail>?>(null, name, revision) {
        value = DetailLoad(io { runCatching { env.engine.getArtistDetail(name) }.getOrNull() })
    }
    val detail = load?.value
    if (detail == null) {
        Column(Modifier.fillMaxSize()) {
            ScreenHeader("Artist", onBack = { env.nav.pop() })
            if (load != null) EmptyMessage("Artist not found")
        }
        return
    }

    val artist = detail.artist
    val albums = detail.albums
    val artistPictures by env.library.artistPictures.collectAsStateWithLifecycle()
    val customKeys by env.library.artistCustomPictureKeys.collectAsStateWithLifecycle()
    val notice by env.library.artistPictureNotice.collectAsStateWithLifecycle()
    LaunchedEffect(artist.pictureKey) {
        env.library.ensureArtistPicture(artist.pictureKey, artist.name)
    }
    val portraitPath = artistPictures[artist.pictureKey]
    val hasCustomPicture = artist.pictureKey in customKeys
    val heroGlow by produceState<Color?>(null, portraitPath) {
        // No portrait: a neutral surface, never the playing track's glow through the hero.
        value = env.library.detailPalette(portraitPath)?.glow
    }

    val picturePicker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri: Uri? ->
        if (uri != null) env.library.setCustomArtistPicture(artist.pictureKey, uri)
    }
    fun pickPicture() = picturePicker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))

    fun playAll(shuffled: Boolean) {
        scope.launch {
            val ids = runCatching { env.library.getArtistTrackIds(artist.name) }.getOrDefault(emptyList())
            if (ids.isEmpty()) return@launch
            if (shuffled) env.playback.playTracksShuffled(ids) else env.playback.playTracks(ids, null)
        }
    }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Space.L)) {
        item(key = "header", contentType = "header") {
            DetailHero(
                coverPath = portraitPath,
                coverShape = AppRadii.artist,
                coverContent = {
                    ArtistAvatar(portraitPath, size = 212.dp, shape = AppRadii.artist)
                },
                title = artist.name,
                meta = "${pluralCount(artist.albumCount, "album", "albums")} · ${pluralCount(artist.trackCount, "track", "tracks")}",
                heroGlow = heroGlow,
                tintFromDetail = true,
                header = {
                    ScreenHeader("Artist", onBack = { env.nav.pop() }) {
                        IconTap(
                            AppIcons.Edit,
                            "Change artist image",
                            AppColors.Text,
                            iconSize = Dimens.IconMd,
                        ) { pickPicture() }
                    }
                },
                actions = {
                    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                        DetailActionButtons(
                            onPlay = { playAll(shuffled = false) },
                            onShuffle = { playAll(shuffled = true) },
                            enabled = albums.isNotEmpty(),
                            playLabel = "Play all",
                        )
                        if (hasCustomPicture) {
                            Text(
                                "Reset image",
                                modifier = Modifier
                                    .heightIn(min = Dimens.Touch)
                                    .clip(AppRadii.control)
                                    .pressable(pressedScale = 0.95f) {
                                        env.library.resetCustomArtistPicture(artist.pictureKey, artist.name)
                                    }
                                    .wrapContentHeight(Alignment.CenterVertically)
                                    .padding(horizontal = Space.M),
                                color = AppColors.TextDim,
                                style = AppType.Button,
                            )
                        }
                    }
                },
            )
        }
        notice?.let { message ->
            item(key = "notice", contentType = "notice") {
                ArtistPictureNotice(message, onDismiss = { env.library.dismissArtistPictureNotice() })
            }
        }
        if (albums.isEmpty()) {
            item(key = "empty", contentType = "empty") { EmptyMessage("No albums") }
        } else {
            item(key = "albums-title", contentType = "section") {
                SectionTitle("Albums", Modifier.padding(start = Space.Gutter, end = Space.Gutter, top = Space.M, bottom = Space.Compact))
            }
        }
        items(albums, key = { it.key }, contentType = { "album" }) { album ->
            Column(Modifier.fillMaxWidth().enterOnce(enter, album.key)) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .pressable(pressedScale = 0.985f) { env.nav.push(Route.Album(album.key)) }
                        .padding(horizontal = Space.Gutter, vertical = Dimens.RowPadV),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Dimens.RowGap),
                ) {
                    val coverShape = AppRadii.cover
                    Box(Modifier.size(64.dp).clip(coverShape)) {
                        Cover(album.thumbPath, Modifier.fillMaxSize(), bordered = false, shape = coverShape)
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Xs)) {
                        Text(
                            album.name,
                            color = AppColors.Text,
                            style = AppType.RowTitle,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            buildList {
                                if (album.year > 0) add(album.year.toString())
                                add(pluralCount(album.trackCount, "track", "tracks"))
                            }.joinToString(" · "),
                            color = AppColors.TextDim,
                            style = AppType.RowMeta,
                        )
                        val quality = album.qualityLabel
                        if (quality != null) {
                            QualityPill(quality)
                        }
                    }
                    Icon(AppIcons.ChevronRight, null, tint = AppColors.TextMute, modifier = Modifier.size(Dimens.IconS))
                }
                AppDivider(Modifier.padding(horizontal = Space.Gutter))
            }
        }
    }
}

/** Inline banner for a failed custom artist picture. */
@Composable
private fun ArtistPictureNotice(message: String, onDismiss: () -> Unit) {
    val shape = AppRadii.card
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Space.Gutter, vertical = Space.Compact)
            .clip(shape)
            .background(AppColors.ErrorContainer, shape)
            .padding(start = Space.M, end = Space.Xs, top = Space.Hair, bottom = Space.Hair),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.S),
    ) {
        Text(
            message,
            modifier = Modifier.weight(1f),
            color = AppColors.OnErrorContainer,
            style = AppType.RowMeta,
        )
        IconTap(AppIcons.Close, "Dismiss", AppColors.OnErrorContainer, iconSize = Dimens.IconS, onClick = onDismiss)
    }
}
