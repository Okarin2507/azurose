package dev.okarin.rustygrade.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Dp
import coil3.compose.AsyncImage
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.Dimens
import java.io.File

/** Cover art from a cache file, or an album glyph when there is none. */
@Composable
fun Cover(
    path: String?,
    modifier: Modifier = Modifier,
    size: Dp? = null,
    bordered: Boolean = false,
    shape: Shape = AppRadii.cover,
) {
    val file = remember(path) { path?.let(::File) }
    val sized = if (size != null) modifier.size(size) else modifier
    val base = sized
        .clip(shape)
        .background(AppColors.Card, shape)
        .then(if (bordered) Modifier.border(BorderStroke(Dimens.Stroke, AppColors.LineSoft), shape) else Modifier)
    if (file == null) {
        Box(base, contentAlignment = Alignment.Center) {
            Icon(AppIcons.Album, null, tint = AppColors.TextMute, modifier = Modifier.fillMaxSize(0.4f))
        }
    } else {
        AsyncImage(file, null, base, contentScale = ContentScale.Crop)
    }
}

/**
 * Artist portrait: the cached picture when there is one, otherwise the generic person glyph on a
 * circular surface. Never falls back to album art: a portrait-less artist must not look like an album.
 */
@Composable
fun ArtistAvatar(
    picturePath: String?,
    size: Dp,
    modifier: Modifier = Modifier,
    shape: Shape = AppRadii.artist,
) {
    if (picturePath != null) {
        Cover(picturePath, modifier, size = size, shape = shape)
        return
    }
    val base = modifier
        .size(size)
        .clip(shape)
        .background(AppColors.Card, shape)
        .border(BorderStroke(Dimens.Stroke, AppColors.LineSoft), shape)
    Box(base, contentAlignment = Alignment.Center) {
        Icon(AppIcons.Person, null, tint = AppColors.TextMute, modifier = Modifier.fillMaxSize(0.4f))
    }
}
