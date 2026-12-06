package dev.okarin.rustygrade.ui

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.compose.currentStateAsState
import dev.okarin.rustygrade.CollectionsViewModel
import dev.okarin.rustygrade.LibraryViewModel
import dev.okarin.rustygrade.media.PlaybackHub
import dev.okarin.rustygrade.ui.components.AppDivider
import dev.okarin.rustygrade.ui.components.LocalIsPlaying
import dev.okarin.rustygrade.ui.components.LocalLikedIds
import dev.okarin.rustygrade.ui.components.LocalNowPlayingId
import dev.okarin.rustygrade.ui.components.MiniBar
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.motion.ScreenMove
import dev.okarin.rustygrade.ui.motion.screenTransform
import dev.okarin.rustygrade.ui.nav.NavState
import dev.okarin.rustygrade.ui.nav.Route
import dev.okarin.rustygrade.ui.nav.Tab
import dev.okarin.rustygrade.ui.nav.encodeRoute
import dev.okarin.rustygrade.ui.nav.poppedRouteKeys
import dev.okarin.rustygrade.ui.nav.routeKeys
import dev.okarin.rustygrade.ui.screens.AlbumDetailScreen
import dev.okarin.rustygrade.ui.screens.ArtistDetailScreen
import dev.okarin.rustygrade.ui.screens.LibraryScreen
import dev.okarin.rustygrade.ui.screens.NowPlayingScreen
import dev.okarin.rustygrade.ui.screens.PlaylistDetailScreen
import dev.okarin.rustygrade.ui.screens.PlaylistsScreen
import dev.okarin.rustygrade.ui.screens.SearchScreen
import dev.okarin.rustygrade.ui.screens.SettingsScreen
import dev.okarin.rustygrade.ui.screens.SmartPlaylistEditorScreen
import dev.okarin.rustygrade.ui.screens.TagEditorScreen
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.LocalMotionEnabled
import dev.okarin.rustygrade.ui.theme.Motion
import dev.okarin.rustygrade.ui.theme.RustygradeTheme
import dev.okarin.rustygrade.ui.theme.Space
import dev.okarin.rustygrade.ui.theme.ThemePrefs
import dev.okarin.rustygrade.ui.theme.animatedAccent
import dev.okarin.rustygrade.ui.theme.animatedTheme
import dev.okarin.rustygrade.ui.theme.motionTween
import dev.okarin.rustygrade.ui.theme.rememberSystemAnimationsOn
import dev.okarin.rustygrade.ui.theme.resolveTheme
import uniffi.rustygrade_ffi.RustygradeEngine

/** The app shell: current screen, persistent mini-bar, bottom navigation, full-screen player overlay. */
@Composable
fun RustygradeShell(
    engine: RustygradeEngine,
    library: LibraryViewModel,
    collections: CollectionsViewModel,
    onFolderPicked: (Uri) -> Unit,
) {
    val nav = rememberSaveable(saver = NavState.Saver) { NavState() }
    val actions = rememberScanActions(library, onFolderPicked)
    val env = remember(engine, library, collections, nav, actions) {
        UiEnv(engine, (library.getApplication<android.app.Application>() as dev.okarin.rustygrade.RustygradeApp).player, library, collections, nav, actions.scan, actions.addFolder)
    }
    val target by library.accent.collectAsStateWithLifecycle()
    val glow by animatedAccent(target.glow)

    BackHandler(enabled = nav.playerOpen || nav.canPop || nav.tab != Tab.Library) { nav.back() }

    val playerState = PlaybackHub.state.collectAsStateWithLifecycle()
    val nowPlayingId by remember { derivedStateOf { playerState.value?.current?.id } }
    val hasTrack = nowPlayingId != null
    val isPlaying by PlaybackHub.isPlaying.collectAsStateWithLifecycle()
    val lifecycleState by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val isResumed = lifecycleState.isAtLeast(Lifecycle.State.RESUMED)
    val powerSave = rememberPowerSaveMode()
    val motionEnabled = !powerSave && rememberSystemAnimationsOn()
    val likedIds = collections.liked.collectAsStateWithLifecycle()
    val settings by library.settings.collectAsStateWithLifecycle()
    val collectionsRefreshTick by library.collectionsRefreshTick.collectAsStateWithLifecycle()
    LaunchedEffect(collectionsRefreshTick) {
        if (collectionsRefreshTick > 0) collections.reload()
    }
    LaunchedEffect(settings?.scanOnStartup) {
        if (settings?.scanOnStartup == true && LibraryViewModel.claimStartupScan()) actions.scan()
    }
    val context = LocalContext.current
    // Until settings are loaded, keep the color scheme from the last run so cold start does not flash.
    val savedScheme = remember { ThemePrefs.read(context) }
    val colorScheme = settings?.colorScheme ?: savedScheme
    LaunchedEffect(colorScheme) { ThemePrefs.write(context, colorScheme) }

    val systemDark = isSystemInDarkTheme()
    val wantedTheme = remember(colorScheme, systemDark, target) {
        resolveTheme(
            colorScheme = colorScheme,
            systemDark = systemDark,
            cover = target,
        )
    }
    val theme = animatedTheme(wantedTheme, motionEnabled)
    // The full-screen player is drawn over artwork: light icons there in every color scheme.
    SystemBarAppearance(lightBars = !theme.tokens.dark && !nav.playerOpen)

    RustygradeTheme(theme, glow) {
        CompositionLocalProvider(
            LocalEnv provides env,
            LocalNowPlayingId provides nowPlayingId,
            LocalLikedIds provides likedIds,
            LocalPowerSaveMode provides powerSave,
            // Shell pulses (rows, mini-bar marquee) stop while backgrounded or covered by the player.
            LocalIsPlaying provides (isPlaying && isResumed && !nav.playerOpen),
            LocalMotionEnabled provides motionEnabled,
        ) {
            // Height of the mini-bar + bottom navigation (incl. the navigation-bar inset). The keyboard
            // overlaps this chrome rather than pushing it up, so the content must only pad for the
            // part of the keyboard that really covers it (screens apply `imePadding()` themselves).
            var chromeHeightPx by remember { mutableIntStateOf(0) }
            val chromeHeight = with(LocalDensity.current) { chromeHeightPx.toDp() }
            // While an overlay is visibly open, the shell underneath must not be reachable by TalkBack
            // or Switch Access.
            val overlayOpen = nav.playerOpen
            Box(Modifier.fillMaxSize().background(AppColors.Background)) {
                Column(
                    Modifier
                        .fillMaxSize()
                        .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top))
                        .then(if (overlayOpen) Modifier.clearAndSetSemantics {} else Modifier),
                ) {
                    Box(
                        Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .consumeWindowInsets(PaddingValues(bottom = chromeHeight)),
                    ) { Content(nav) }
                    Column(Modifier.onSizeChanged { chromeHeightPx = it.height }) {
                        if (hasTrack) MiniBar(onExpand = { nav.playerOpen = true })
                        // The tag editor is a focused sub-flow: switching tabs mid-save would dispose it.
                        if (nav.current !is Route.TagEditor) BottomNav(nav) else NavigationBarSpacer()
                    }
                }
                AnimatedVisibility(
                    visible = nav.playerOpen,
                    // The liquid blot is the reveal; this only keeps the screen composed while it closes (420 ms).
                    enter = androidx.compose.animation.EnterTransition.None,
                    // Fully opaque for the whole close of the blot, then gone; at once when motion is off.
                    exit = if (motionEnabled) {
                        fadeOut(tween(durationMillis = 1, delayMillis = Motion.PlayerExitDelayMs))
                    } else {
                        ExitTransition.None
                    },
                ) {
                    CompositionLocalProvider(LocalIsPlaying provides (isPlaying && isResumed)) {
                        NowPlayingScreen(onClose = { nav.playerOpen = false })
                    }
                }
            }
        }
    }
}

@Composable
private fun Content(nav: NavState) {
    val route = nav.current
    // Each screen keeps its saved state (scroll position, text fields) while it is not shown, so
    // going back from an album returns to the same place in the library.
    val holder = rememberSaveableStateHolder()
    // Saved state of detail screens that were popped is dropped; tab roots stay for tab switches.
    val live = nav.routeKeys()
    val seen = remember { HashSet<String>() }
    LaunchedEffect(live) {
        poppedRouteKeys(seen, live).forEach(holder::removeState)
        seen.clear()
        seen.addAll(live)
    }
    val motion = LocalMotionEnabled.current
    AnimatedContent(
        targetState = ScreenKey(route, nav.tab, nav.depth),
        transitionSpec = {
            val move = when {
                initialState.tab != targetState.tab -> ScreenMove.Switch
                targetState.depth > initialState.depth -> ScreenMove.Push
                targetState.depth < initialState.depth -> ScreenMove.Pop
                else -> ScreenMove.Switch
            }
            screenTransform(move, motion)
        },
        contentKey = { it.saveKey },
        label = "screen",
    ) { key ->
        val r = key.route
        val tab = key.tab
        holder.SaveableStateProvider(key = key.saveKey) {
            when (r) {
                is Route.Album -> AlbumDetailScreen(r.key)
                is Route.Artist -> ArtistDetailScreen(r.name)
                is Route.Playlist -> PlaylistDetailScreen(r.kind)
                is Route.SmartEditor -> SmartPlaylistEditorScreen(r.id)
                is Route.TagEditor -> TagEditorScreen(r.target)
                null -> when (tab) {
                    Tab.Library -> LibraryScreen()
                    Tab.Playlists -> PlaylistsScreen()
                    Tab.Search -> SearchScreen()
                    Tab.Settings -> SettingsScreen()
                }
            }
        }
    }
}

/** What the content area shows: the [route] on top of [tab]'s stack, [depth] routes deep. */
private data class ScreenKey(val route: Route?, val tab: Tab, val depth: Int) {
    val saveKey: String get() = if (route == null) "tab:${tab.name}" else encodeRoute(route)
}

@Composable
private fun BottomNav(nav: NavState) {
    val activeIconTint = AppColors.OnActiveContainer
    val motion = LocalMotionEnabled.current
    val tabs = Tab.entries
    Column(Modifier.fillMaxWidth().background(AppColors.SurfaceDeep).navigationBarsPadding()) {
        AppDivider()
        Row(
            Modifier.fillMaxWidth().height(Dimens.NavBarHeight).selectableGroup(),
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            tabs.forEach { tab ->
                val active = nav.tab == tab
                val icon = when (tab) {
                    Tab.Library -> AppIcons.Album
                    Tab.Playlists -> AppIcons.QueueMusic
                    Tab.Search -> AppIcons.Search
                    Tab.Settings -> AppIcons.Tune
                }
                val tint by animateColorAsState(
                    if (active) activeIconTint else AppColors.TextDim,
                    motionTween(Motion.ReleaseMs, motion),
                    label = "tab-tint",
                )
                val labelColor by animateColorAsState(
                    if (active) AppColors.Text else AppColors.TextDim,
                    motionTween(Motion.ReleaseMs, motion),
                    label = "tab-label",
                )
                val pillBg by animateColorAsState(
                    if (active) AppColors.ActiveContainer else AppColors.SurfaceDeep.copy(alpha = 0f),
                    motionTween(Motion.ReleaseMs, motion),
                    label = "tab-pill",
                )
                val lift by animateFloatAsState(if (active) 1f else 0f, motionTween(Motion.ScreenMs, motion), label = "tab-lift")
                Column(
                    Modifier.weight(1f).fillMaxSize().selectable(
                        selected = active,
                        role = Role.Tab,
                        onClick = { nav.selectTab(tab) },
                    ),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(Space.Hair, Alignment.CenterVertically),
                ) {
                    Box(
                        Modifier.width(56.dp).height(28.dp).clip(CircleShape).background(pillBg),
                        contentAlignment = Alignment.Center,
                    ) {
                        // The label right below names the tab; a second description would be read twice.
                        Icon(
                            icon,
                            null,
                            tint = tint,
                            modifier = Modifier
                                .size(21.dp)
                                .graphicsLayer {
                                    val s = 1f + 0.08f * lift
                                    scaleX = s
                                    scaleY = s
                                },
                        )
                    }
                    Text(
                        tab.label,
                        color = labelColor,
                        style = if (active) AppType.NavLabelActive else AppType.NavLabel,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        }
    }
}

/** Dark status / navigation bar icons over light surfaces, light ones otherwise. */
@Composable
private fun SystemBarAppearance(lightBars: Boolean) {
    val view = LocalView.current
    if (view.isInEditMode) return
    val activity = androidx.activity.compose.LocalActivity.current
    SideEffect {
        val window = (activity ?: view.context as? android.app.Activity)?.window ?: return@SideEffect
        val controller = WindowCompat.getInsetsController(window, view)
        if (controller.isAppearanceLightStatusBars != lightBars) controller.isAppearanceLightStatusBars = lightBars
        if (controller.isAppearanceLightNavigationBars != lightBars) controller.isAppearanceLightNavigationBars = lightBars
    }
}

/** Keeps the bottom navigation-bar inset (and its backdrop) when the navigation bar itself is hidden. */
@Composable
private fun NavigationBarSpacer() {
    Box(Modifier.fillMaxWidth().background(AppColors.SurfaceDeep).navigationBarsPadding())
}
