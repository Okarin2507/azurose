package dev.okarin.azurose.online.ytm

import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.lifecycleScope
import dev.okarin.azurose.ui.components.PrimaryButton
import dev.okarin.azurose.ui.theme.CoverColors
import dev.okarin.azurose.ui.theme.AzuroseTheme
import dev.okarin.azurose.ui.theme.Space
import dev.okarin.azurose.ui.theme.ThemePrefs
import dev.okarin.azurose.ui.theme.resolveTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Confirming share target (`ACTION_SEND`) for importing a `cookies.txt` file or cookie text
 * shared from a browser or file manager into [YtmAuthStore]. Cookies never leave the device and
 * are never printed in the UI or logs.
 */
class YtmShareImportActivity : ComponentActivity() {
    private var shared by mutableStateOf<YtmCookieImport.SharedCookies?>(null)
    private var busy by mutableStateOf(false)
    private var error by mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        lifecycleScope.launch {
            val loaded = withContext(Dispatchers.IO) {
                YtmCookieImport.readShared(this@YtmShareImportActivity, intent)
            }
            if (loaded == null) {
                Toast.makeText(
                    this@YtmShareImportActivity,
                    "Could not read cookies from the shared item",
                    Toast.LENGTH_LONG,
                ).show()
                finish()
                return@launch
            }
            shared = loaded
        }
        setContent {
            val scheme = remember { ThemePrefs.read(this) }
            val dark = isSystemInDarkTheme()
            val replacing = remember { Ytm.auth.current != null }
            AzuroseTheme(resolveTheme(scheme, dark, CoverColors())) {
                val s = shared ?: return@AzuroseTheme
                val colors = MaterialTheme.colorScheme
                AlertDialog(
                    onDismissRequest = { if (!busy) finish() },
                    title = {
                        Text(if (replacing) "Replace YouTube Music sign-in?" else "Sign in to YouTube Music?")
                    },
                    text = {
                        Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
                            val from = s.label?.let { " from \"$it\"" } ?: ""
                            Text(
                                "Import YouTube Music cookies$from into Azurose? " +
                                    "They stay on this device only and are never included in backups.",
                                style = MaterialTheme.typography.bodyMedium,
                            )
                            error?.let {
                                Text(it, color = colors.error, style = MaterialTheme.typography.bodySmall)
                            }
                        }
                    },
                    confirmButton = {
                        PrimaryButton(
                            label = if (busy) "Signing in…" else "Sign in",
                            enabled = !busy,
                            onClick = {
                                busy = true
                                error = null
                                lifecycleScope.launch {
                                    val err = withContext(Dispatchers.IO) { YtmCookieImport.signIn(s.text) }
                                    if (err == null) {
                                        Toast.makeText(
                                            this@YtmShareImportActivity,
                                            "Signed in to YouTube Music",
                                            Toast.LENGTH_LONG,
                                        ).show()
                                        finish()
                                    } else {
                                        busy = false
                                        error = err
                                    }
                                }
                            },
                        )
                    },
                    dismissButton = {
                        TextButton(onClick = { finish() }, enabled = !busy) { Text("Cancel") }
                    },
                )
            }
        }
    }
}
