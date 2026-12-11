package dev.okarin.azurose.feature.ytm

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.azurose.app.LocalEnv
import dev.okarin.azurose.app.io
import dev.okarin.azurose.feature.settings.Caption
import dev.okarin.azurose.feature.settings.SettingLabel
import dev.okarin.azurose.feature.settings.SettingsPanel
import dev.okarin.azurose.feature.settings.ToggleRow
import dev.okarin.azurose.online.ytm.Ytm
import dev.okarin.azurose.ui.components.AppOutlinedButton
import dev.okarin.azurose.ui.components.DangerOutlinedButton
import dev.okarin.azurose.ui.components.PrimaryButton
import dev.okarin.azurose.ui.components.SegmentedOptionsRow
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.theme.Space
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.launch

/**
 * Settings → YouTube Music: the switch, the account (in-app Google sign-in, plus browser guide /
 * cookies.txt / pasted header fallbacks; stored on this device only and never in backups), stream
 * quality, Autoplay Radio and the music-video height.
 */
@Composable
fun YtmSettingsPanel() {
    val env = LocalEnv.current
    val scope = rememberCoroutineScope()
    val scheme = MaterialTheme.colorScheme
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val account by Ytm.auth.account.collectAsStateWithLifecycle()
    val expired by Ytm.auth.expired.collectAsStateWithLifecycle()
    val webLogin = rememberYtmWebLogin()
    val importer = rememberYtmCookieImporter()
    var browserGuideOpen by remember { mutableStateOf(false) }
    var pasteOpen by remember { mutableStateOf(false) }
    var signingOut by remember { mutableStateOf(false) }
    val s = settings ?: return

    fun save(
        enabled: Boolean = s.ytmEnabled,
        quality: String = s.ytmQuality,
        autoplay: Boolean = s.ytmAutoplayRadio,
        height: Int = s.ytmVideoMaxHeight.toInt(),
    ) = env.library.setYtmSettings(enabled, quality, autoplay, height)

    SettingsPanel("YouTube Music") {
        ToggleRow(
            "YouTube Music",
            s.ytmEnabled,
            { save(enabled = it) },
            caption = "Browse, search and stream YouTube Music. Streams play in the same queue but never join " +
                "your library; plays are kept in listening history. Replaces Stats in the bottom bar.",
        )
        if (!s.ytmEnabled) return@SettingsPanel

        HorizontalDivider(color = scheme.outlineVariant)
        SettingLabel("Account")
        val a = account
        if (a != null) {
            val until = a.expiresAt?.let { DateFormat.getDateInstance().format(Date(it * 1000)) }
            Caption(
                if (expired) "Sign-in expired: sign in again." else "Signed in" + (until?.let { " · cookies valid until $it" } ?: ""),
                color = if (expired) scheme.error else scheme.onSurfaceVariant,
            )
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.M)) {
                if (expired) PrimaryButton("Sign in again", onClick = webLogin, modifier = Modifier.weight(1f))
                DangerOutlinedButton(
                    if (signingOut) "Signing out…" else "Sign out",
                    enabled = !signingOut,
                    onClick = {
                        signingOut = true
                        scope.launch {
                            try {
                                io { Ytm.signOut() }
                            } finally {
                                signingOut = false
                            }
                        }
                    },
                    modifier = Modifier.weight(1f),
                )
            }
        } else {
            Caption("Optional. Signing in adds your mixes, library, liked songs and Premium audio quality.")
            PrimaryButton("Sign in with Google", onClick = webLogin, modifier = Modifier.fillMaxWidth(), icon = AppIcons.Person)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.M)) {
                AppOutlinedButton(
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
            TextButton(onClick = { browserGuideOpen = true }, modifier = Modifier.fillMaxWidth()) {
                Text("Trouble signing in? Import from your browser")
            }
        }
        Caption("The sign-in stays on this device only. It is never included in backups or exports.")
        if (a != null && !Ytm.decipher.supported) {
            Caption(
                "This device's WebView cannot run the signed-in stream decoder; standard streams are used.",
                color = scheme.primary,
            )
        }

        HorizontalDivider(color = scheme.outlineVariant)
        Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
            SettingLabel("Audio quality")
            SegmentedOptionsRow(
                options = listOf("low" to "Low", "normal" to "Normal", "high" to "High"),
                selected = s.ytmQuality,
                onSelect = { save(quality = it) },
                modifier = Modifier.fillMaxWidth(),
            )
            Caption("Low ≈ 70 kbps, Normal ≈ 160 kbps, High = best available (256 kbps Opus with Premium).")
        }
        ToggleRow(
            "Autoplay radio",
            s.ytmAutoplayRadio,
            { save(autoplay = it) },
            caption = "When the queue ends on a YouTube Music song, keep playing similar songs.",
        )
        Column(verticalArrangement = Arrangement.spacedBy(Space.S)) {
            SettingLabel("Music video quality")
            SegmentedOptionsRow(
                options = listOf(480 to "480p", 720 to "720p", 1080 to "1080p"),
                selected = s.ytmVideoMaxHeight.toInt(),
                onSelect = { save(height = it) },
                modifier = Modifier.fillMaxWidth(),
            )
            Caption("Highest video shown by the Video switch in Now Playing. Lower saves data and battery.")
        }
    }

    if (browserGuideOpen) {
        YtmSignInSheet(onDismiss = { browserGuideOpen = false })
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
