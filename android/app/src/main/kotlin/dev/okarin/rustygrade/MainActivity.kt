package dev.okarin.rustygrade

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.drawable.toDrawable
import dev.okarin.rustygrade.ui.OrbitApp
import dev.okarin.rustygrade.ui.theme.CoverColors
import dev.okarin.rustygrade.ui.theme.ThemePrefs
import dev.okarin.rustygrade.ui.theme.UiThemes
import dev.okarin.rustygrade.ui.theme.resolveTheme

class MainActivity : ComponentActivity() {
    private val library: LibraryViewModel by viewModels()
    private val collections: CollectionsViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val choice = ThemePrefs.read(this)
        val dark = choice.isDark(resources.configuration)
        val clear = Color.Transparent.toArgb()
        val bars = if (dark) SystemBarStyle.dark(clear) else SystemBarStyle.light(clear, clear)
        enableEdgeToEdge(statusBarStyle = bars, navigationBarStyle = bars)
        val engine = (application as RustygradeApp).engine
        val initialBg = resolveTheme(
            uiTheme = if (choice.material) UiThemes.MATERIAL else UiThemes.LONETRAIL,
            colorScheme = choice.colorScheme,
            systemDark = dark,
            cover = CoverColors(),
        ).tokens.background
        window.setBackgroundDrawable(initialBg.toArgb().toDrawable())
        setContent {
            OrbitApp(
                engine = engine,
                library = library,
                collections = collections,
                onFolderPicked = { uri ->
                    try {
                        // Without a persisted grant the folder is unreadable after the process dies.
                        try {
                            contentResolver.takePersistableUriPermission(
                                uri,
                                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                            )
                        } catch (_: SecurityException) {
                            // Some providers only offer read access: scanning and playing still work.
                            contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        }
                        library.addTreeAndRescan(uri.toString())
                    } catch (e: SecurityException) {
                        library.reportError("This folder cannot be remembered: ${e.message}")
                    }
                },
            )
        }
    }
}
