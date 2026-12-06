package dev.okarin.rustygrade.ui.screens

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import dev.okarin.rustygrade.ui.components.SectionTitle
import dev.okarin.rustygrade.ui.motion.pressScale
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space

/**
 * A settings group panel: a [title] above a Material 3 card holding [content].
 */
@Composable
internal fun SettingsPanel(
    title: String,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = AppRadii.card
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Space.S)) {
        SectionTitle(title)
        Box(Modifier.fillMaxWidth()) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(shape)
                    .background(AppColors.Card, shape)
                    .padding(horizontal = Space.L, vertical = Space.M),
                verticalArrangement = Arrangement.spacedBy(Space.M),
                content = content,
            )
        }
    }
}

/** Material 3 [Switch] in theme colors. Pass null [onCheckedChange] when a parent owns the toggle gesture. */
@Composable
internal fun AppSwitch(checked: Boolean, onCheckedChange: ((Boolean) -> Unit)?) {
    Switch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        colors = SwitchDefaults.colors(
            checkedThumbColor = AppColors.OnPrimary,
            checkedTrackColor = AppColors.Primary,
            checkedBorderColor = AppColors.Primary,
            uncheckedThumbColor = AppColors.TextDim,
            uncheckedTrackColor = AppColors.Field,
            uncheckedBorderColor = AppColors.Line,
        ),
    )
}

/** A label (and optional dim [caption]) on the left, an [AppSwitch] on the right. */
@Composable
internal fun ToggleRow(
    label: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    caption: String? = null,
) {
    // One toggleable node for the whole row: TalkBack reads the label and the state together.
    // The press scale is driven from the toggle's own interaction source so the Switch role stays.
    val source = remember { MutableInteractionSource() }
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = Dimens.Touch)
            .pressScale(source, pressedScale = 0.985f)
            .toggleable(
                value = checked,
                interactionSource = source,
                indication = LocalIndication.current,
                role = Role.Switch,
                onValueChange = onCheckedChange,
            ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.M),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Space.Hair)) {
            SettingLabel(label)
            if (caption != null) Caption(caption)
        }
        AppSwitch(checked, null)
    }
}

/** The label of a setting row (`Crossfade`, `ReplayGain`). */
@Composable
internal fun SettingLabel(text: String, modifier: Modifier = Modifier, color: Color = AppColors.Text) {
    Text(text, modifier, color = color, style = AppType.Button)
}

/** A readable secondary caption line. */
@Composable
internal fun Caption(text: String, modifier: Modifier = Modifier, color: Color = AppColors.TextDim) {
    Text(text, modifier, color = color, style = AppType.RowMeta)
}
