package dev.okarin.rustygrade.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/**
 * Named Material 3 text roles. System sans everywhere with Material 3 weights and tracking;
 * numeric counters use tabular figures (`tnum`) so timers and counts do not jitter.
 * Color is supplied by the caller.
 */
object AppType {
    private fun label(size: Double, weight: FontWeight, tracking: Double, line: Double = size + 4) = TextStyle(
        fontFamily = Sans,
        fontSize = (size + 1.0).sp,
        fontWeight = if (weight == FontWeight.Normal) FontWeight.Normal else FontWeight.Medium,
        letterSpacing = (if (tracking > 0.0) 0.1 else 0.0).sp,
        lineHeight = (line + 2.0).sp,
    )

    private fun num(size: Double, weight: FontWeight, line: Double = size + 4) = TextStyle(
        fontFamily = Sans,
        fontSize = (size + 1.0).sp,
        fontWeight = if (weight == FontWeight.Normal) FontWeight.Normal else FontWeight.Medium,
        lineHeight = (line + 2.0).sp,
        fontFeatureSettings = "tnum",
    )

    private fun sans(size: Double, weight: FontWeight, line: Double = size + 6) =
        TextStyle(fontFamily = Sans, fontSize = size.sp, fontWeight = weight, lineHeight = line.sp)

    val ScreenTitle = sans(22.0, FontWeight.Normal, 28.0)
    val HeroTitle = sans(22.0, FontWeight.Bold, 28.0)
    val Section = sans(14.0, FontWeight.Medium, 20.0).copy(letterSpacing = 0.1.sp)
    val Button = sans(14.0, FontWeight.Medium, 20.0).copy(letterSpacing = 0.1.sp)
    val Chip = sans(14.0, FontWeight.Medium, 20.0).copy(letterSpacing = 0.1.sp)
    val NavLabel = sans(12.0, FontWeight.Medium, 16.0).copy(letterSpacing = 0.5.sp)
    val NavLabelActive = sans(12.0, FontWeight.Bold, 16.0).copy(letterSpacing = 0.5.sp)
    val Badge = label(10.0, FontWeight.SemiBold, 0.5)
    val HeroMeta = label(10.0, FontWeight.SemiBold, 0.8)
    val CardBadge = label(10.0, FontWeight.SemiBold, 0.4)
    val Numeric = num(12.0, FontWeight.Normal)
    val NumericBold = num(12.0, FontWeight.Bold)
    val Label = label(12.0, FontWeight.Normal, 1.0, 18.0)
    val LabelBold = label(12.0, FontWeight.Bold, 1.0, 18.0)
    val TabChip = label(11.0, FontWeight.Medium, 0.9)
    val TabChipActive = label(11.0, FontWeight.Bold, 0.9)
    val MicroBadge = label(9.0, FontWeight.Bold, 0.8)
    val Status = label(11.0, FontWeight.Normal, 0.0)
    val StatusBold = label(11.0, FontWeight.Bold, 0.0)
    val Counter = num(11.0, FontWeight.Normal)
    val CountBold = num(12.0, FontWeight.Bold)
    val ViewTab = label(12.0, FontWeight.Medium, 1.0)
    val ViewTabActive = label(12.0, FontWeight.Bold, 1.0)
    val DialogTitle = sans(22.0, FontWeight.Normal, 28.0)
    val BrandTitle = sans(18.0, FontWeight.SemiBold, 24.0)

    val RowTitle = sans(14.0, FontWeight.SemiBold, 19.0)
    val RowTitleActive = sans(14.0, FontWeight.Bold, 19.0)
    val RowTitleSoft = sans(14.0, FontWeight.Medium, 19.0)
    val RowMeta = sans(12.0, FontWeight.Normal, 16.0)
    val CardTitle = sans(13.0, FontWeight.SemiBold, 17.0)
    val SheetTitle = sans(15.0, FontWeight.SemiBold, 20.0)
    val CardMeta = sans(12.0, FontWeight.Normal, 16.0)
    val TileTitle = sans(12.0, FontWeight.SemiBold, 16.0)
    val ArtistName = sans(15.0, FontWeight.Medium, 20.0)
    val ArtistMeta = label(11.0, FontWeight.Normal, 0.4)
    val Body = sans(13.0, FontWeight.Normal, 18.0)
    val PreviewTitle = sans(13.0, FontWeight.Medium, 18.0)
    val PreviewMeta = sans(11.0, FontWeight.Normal, 15.0)
    val Input = sans(14.0, FontWeight.Normal, 20.0)
    val Code = TextStyle(fontFamily = Mono, fontSize = 12.sp, fontWeight = FontWeight.Normal, lineHeight = 18.sp)

    /** Text inside a `BasicTextField`, which takes its color from the style. */
    val FieldText: TextStyle @Composable @ReadOnlyComposable get() = Input.copy(color = AppColors.Text)
    val FieldCode: TextStyle @Composable @ReadOnlyComposable get() = Code.copy(color = AppColors.Text)
    val FieldSearch: TextStyle @Composable @ReadOnlyComposable get() = sans(15.0, FontWeight.Normal, 20.0).copy(color = AppColors.Text)

    val PlayerTitle = sans(16.0, FontWeight.Bold, 21.0)
    val PlayerArtist = sans(15.0, FontWeight.Normal, 21.0)
    val LyricLine = sans(16.0, FontWeight.Normal, 24.0)
    val LyricActive = sans(20.0, FontWeight.Bold, 28.0)
    val LyricMid = sans(16.0, FontWeight.Medium, 24.0)
}
