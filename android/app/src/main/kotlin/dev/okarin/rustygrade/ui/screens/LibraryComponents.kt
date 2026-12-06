package dev.okarin.rustygrade.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.okarin.rustygrade.ui.components.AppDivider
import dev.okarin.rustygrade.ui.components.ArtistAvatar
import dev.okarin.rustygrade.ui.components.Cover
import dev.okarin.rustygrade.ui.components.pluralCount
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.motion.pressable
import dev.okarin.rustygrade.ui.theme.Alpha
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.withAlpha
import uniffi.rustygrade_ffi.AlbumSummary
import uniffi.rustygrade_ffi.ArtistInfo

/**
 * Album grid card: rounded cover, title, artist and `year · N tracks`. In select mode the card
 * shows an accent border and a check mark while [selected].
 */
@Composable
fun AlbumCard(
    album: AlbumSummary,
    selecting: Boolean,
    selected: Boolean,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cardShape = AppRadii.card
    val borderStroke = if (selected) BorderStroke(Dimens.Rule, AppColors.Primary) else null
    Column(
        modifier
            .fillMaxWidth()
            // Clip before the clickable so the ripple stays inside the rounded card corners.
            .clip(cardShape)
            .background(AppColors.Card, cardShape)
            .pressable(onLongClick = onLongClick, onClick = onClick)
            .then(if (borderStroke != null) Modifier.border(borderStroke, cardShape) else Modifier),
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(1f)) {
            Cover(album.thumbPath, Modifier.fillMaxSize(), bordered = false, shape = RectangleShape)
            if (selecting) {
                val checkShape = AppRadii.tag
                Box(
                    Modifier
                        .align(Alignment.TopEnd)
                        .padding(Space.S)
                        .size(Dimens.IconL)
                        .clip(checkShape)
                        .background(if (selected) AppColors.Primary else AppColors.Background.withAlpha(Alpha.ScrimMid), checkShape)
                        .border(BorderStroke(Dimens.Stroke, if (selected) AppColors.Primary else AppColors.TextDim), checkShape),
                    contentAlignment = Alignment.Center,
                ) {
                    if (selected) Icon(AppIcons.Check, "Selected", tint = AppColors.OnPrimary, modifier = Modifier.size(Dimens.IconS))
                }
            }
        }
        Column(
            Modifier.padding(horizontal = Dimens.RowPadV, vertical = 9.dp),
            verticalArrangement = Arrangement.spacedBy(Space.Hair),
        ) {
            Text(
                album.name,
                color = if (selected) AppColors.Primary else AppColors.Text,
                style = AppType.CardTitle,
                minLines = 2,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                album.artist,
                color = AppColors.TextDim,
                style = AppType.CardMeta,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            val tracks = pluralCount(album.trackCount, "track", "tracks")
            Text(
                if (album.year > 0) "${album.year} · $tracks" else tracks,
                color = AppColors.TextMute,
                style = AppType.CardMeta,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** One artist in the artists list: portrait or the generic person glyph, name and counts. */
@Composable
fun ArtistRow(
    artist: ArtistInfo,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    picturePath: String? = null,
) {
    Column(modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 64.dp)
                .clip(AppRadii.row)
                .pressable(pressedScale = 0.985f, onClick = onClick)
                .padding(horizontal = Space.Gutter, vertical = Dimens.RowPadV),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Dimens.RowGap),
        ) {
            ArtistAvatar(picturePath, size = Dimens.SheetCover, shape = AppRadii.artist)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
                Text(
                    artist.name,
                    color = AppColors.Text,
                    style = AppType.ArtistName,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    "${pluralCount(artist.albumCount, "album", "albums")} · ${pluralCount(artist.trackCount, "track", "tracks")}",
                    color = AppColors.TextDim,
                    style = AppType.ArtistMeta,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Icon(AppIcons.ChevronRight, null, tint = AppColors.TextMute, modifier = Modifier.size(Dimens.IconS))
        }
        AppDivider(Modifier.padding(horizontal = Space.Gutter))
    }
}
