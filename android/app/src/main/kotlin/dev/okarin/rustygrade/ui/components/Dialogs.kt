package dev.okarin.rustygrade.ui.components

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import dev.okarin.rustygrade.ui.theme.Orbit
import dev.okarin.rustygrade.ui.theme.OrbitType
import dev.okarin.rustygrade.ui.theme.hud

/** The `WARNING` confirmation used before destructive actions. */
@Composable
fun ConfirmDialog(
    message: String,
    confirmLabel: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    title: String = "WARNING",
) {
    val material = Orbit.IsMaterial
    AlertDialog(
        onDismissRequest = onDismiss,
        shape = Orbit.Shapes.dialog,
        containerColor = Orbit.Raised,
        title = {
            Text(
                if (material) hud(title) else title.uppercase(),
                color = Orbit.Danger,
                style = OrbitType.DialogTitle,
            )
        },
        text = { Text(message, color = Orbit.Text, style = OrbitType.Input) },
        confirmButton = {
            TextButton(onClick = onConfirm) {
                Text(hud(confirmLabel), color = Orbit.Danger, style = OrbitType.Button)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(hud("CANCEL"), color = Orbit.TextDim, style = OrbitType.Button) }
        },
    )
}
