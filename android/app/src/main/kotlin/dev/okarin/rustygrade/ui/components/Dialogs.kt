package dev.okarin.rustygrade.ui.components

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType

/** Confirmation dialog used before destructive actions. */
@Composable
fun ConfirmDialog(
    message: String,
    confirmLabel: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    title: String = "Confirm",
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        shape = AppRadii.dialog,
        containerColor = AppColors.Raised,
        title = {
            Text(
                title,
                color = AppColors.Error,
                style = AppType.DialogTitle,
            )
        },
        text = { Text(message, color = AppColors.Text, style = AppType.Input) },
        confirmButton = {
            TextButton(onClick = onConfirm) {
                Text(confirmLabel, color = AppColors.Error, style = AppType.Button)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", color = AppColors.TextDim, style = AppType.Button)
            }
        },
    )
}
