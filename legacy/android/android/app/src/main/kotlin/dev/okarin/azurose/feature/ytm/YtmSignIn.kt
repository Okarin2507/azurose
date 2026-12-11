package dev.okarin.azurose.feature.ytm

import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.okarin.azurose.app.io
import dev.okarin.azurose.feature.settings.Caption
import dev.okarin.azurose.feature.settings.SettingLabel
import dev.okarin.azurose.online.ytm.YtmCookieImport
import dev.okarin.azurose.online.ytm.YtmLoginActivity
import dev.okarin.azurose.ui.components.AppOutlinedButton
import dev.okarin.azurose.ui.components.PrimaryButton
import dev.okarin.azurose.ui.components.SectionTitle
import dev.okarin.azurose.ui.components.TonalButton
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.theme.Space
import kotlinx.coroutines.launch

/** Opens the in-app Google sign-in WebView; [Ytm.auth] updates automatically on completion. */
@Composable
fun rememberYtmWebLogin(): () -> Unit {
    val context = LocalContext.current
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { }
    return remember(launcher, context) { { launcher.launch(YtmLoginActivity.intent(context)) } }
}

/**
 * State and file/text import actions shared between [YtmSignInSheet] and [YtmSettingsPanel].
 */
internal class YtmCookieImporter(
    val busy: Boolean,
    val error: String?,
    val importRaw: (String) -> Unit,
    val pickFile: () -> Unit,
)

@Composable
internal fun rememberYtmCookieImporter(
    onSignedIn: () -> Unit = {},
    showErrorToast: Boolean = true,
): YtmCookieImporter {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val onDone by rememberUpdatedState(onSignedIn)

    fun finishImport(err: String?) {
        busy = false
        if (err == null) {
            Toast.makeText(context, "Signed in to YouTube Music", Toast.LENGTH_LONG).show()
            onDone()
        } else {
            error = err
            if (showErrorToast) Toast.makeText(context, err, Toast.LENGTH_LONG).show()
        }
    }

    fun importRaw(raw: String) {
        if (busy) return
        busy = true
        error = null
        scope.launch { finishImport(io { YtmCookieImport.signIn(raw) }) }
    }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null || busy) return@rememberLauncherForActivityResult
        busy = true
        error = null
        scope.launch {
            val text = io { YtmCookieImport.readText(context, uri) }
            if (text == null) {
                finishImport("This file cannot be read as cookies.txt")
            } else {
                finishImport(io { YtmCookieImport.signIn(text) })
            }
        }
    }

    return YtmCookieImporter(
        busy = busy,
        error = error,
        importRaw = ::importRaw,
        pickFile = { picker.launch(arrayOf("text/*", "application/octet-stream")) },
    )
}

/**
 * Fallback three-step browser cookie import guide for devices or accounts where the in-app WebView
 * sign-in is blocked or impractical.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun YtmSignInSheet(onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scheme = MaterialTheme.colorScheme
    val importer = rememberYtmCookieImporter(onSignedIn = onDismiss, showErrorToast = false)
    var pasteOpen by remember { mutableStateOf(false) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberBottomSheetState(
            initialValue = SheetValue.Hidden,
            enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded),
        ),
    ) {
        Column(
            Modifier
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = Space.Gutter)
                .padding(bottom = Space.Xl),
            verticalArrangement = Arrangement.spacedBy(Space.M),
        ) {
            SectionTitle("Import cookies from browser")
            Caption(
                "Android keeps each browser's cookies private, so signing in with an external browser " +
                    "takes a one-time cookies.txt export or paste.",
            )

            HorizontalDivider(color = scheme.outlineVariant)
            Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                SettingLabel("1. Sign in to YouTube Music")
                Caption("Open music.youtube.com in your browser and sign in to your Google account.")
                PrimaryButton(
                    "Open YouTube Music in browser",
                    onClick = {
                        if (!YtmCookieImport.openInBrowser(context)) {
                            Toast.makeText(context, "No browser app found", Toast.LENGTH_SHORT).show()
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                    icon = AppIcons.Person,
                )
            }

            Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                SettingLabel("2. Export cookies")
                Caption(
                    "Export the cookies for music.youtube.com as cookies.txt (for example with a browser " +
                        "extension like Get cookies.txt LOCALLY) or copy the Cookie header.",
                )
            }

            Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                SettingLabel("3. Import into Azurose")
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.M)) {
                    TonalButton(
                        "Import cookies.txt",
                        onClick = importer.pickFile,
                        enabled = !importer.busy,
                        modifier = Modifier.weight(1f),
                        icon = AppIcons.Upload,
                    )
                    AppOutlinedButton(
                        "Paste cookies",
                        onClick = { pasteOpen = true },
                        enabled = !importer.busy,
                        modifier = Modifier.weight(1f),
                    )
                }
                Caption("Tip: you can also share a cookies.txt file directly to Azurose from your browser or file manager.")
            }

            importer.error?.let {
                Caption(it, color = scheme.error)
            }
            HorizontalDivider(color = scheme.outlineVariant)
            Caption("Your cookies stay on this device only and are never included in backups.")
        }
    }

    if (pasteOpen) {
        PasteCookiesDialog(
            onDismiss = { pasteOpen = false },
            onImport = {
                pasteOpen = false
                importer.importRaw(it)
            },
        )
    }
}

@Composable
internal fun PasteCookiesDialog(onDismiss: () -> Unit, onImport: (String) -> Unit) {
    var text by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Paste cookies") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                Text(
                    "Paste a Cookie header copied from music.youtube.com (browser developer tools), or the " +
                        "contents of a cookies.txt export.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp, max = 240.dp),
                    placeholder = { Text("SAPISID=…; __Secure-3PAPISID=…") },
                )
            }
        },
        confirmButton = { TextButton(onClick = { onImport(text) }, enabled = text.isNotBlank()) { Text("Import") } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
    )
}
