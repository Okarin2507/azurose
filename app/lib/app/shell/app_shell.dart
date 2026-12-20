/// The shell (S1, UX_SPEC §2.2, §4.1): borderless desktop chrome, adaptive
/// navigation, the page, the supporting pane and the player bar.
///
/// `AdaptiveScaffold` (from `azurose_ui`) picks the official navigation
/// component for the window size class and keeps the page's state across a
/// resize. On desktop above 600 dp the legacy horizontal top bar (D-33,
/// WP5.22: brand, Albums/Tracks/Artists/Playlists/Stats/YT Music pills,
/// search pill, Add music, Settings, mini-player and window controls)
/// replaces the left rail; compact desktop keeps the slim title bar and
/// touch platforms keep their adaptive rail/NavigationBar. The shell stacks,
/// top to bottom: the chrome, the page row (content plus the 360 dp
/// "Up next | Lyrics" pane when open), and the persistent player bar, so
/// music is always one action away (§3.7 principle 1, UX_SPEC §2.4).
///
/// Pane rules (§2.2): the pane pushes the content while at least 480 dp of
/// content remains (≥ 920 dp with the touch rail, ≥ 840 dp on desktop where
/// the top bar frees the rail width); below that it overlays as a modal side
/// sheet. On wide windows the full player is a content-area layer (UX-D7,
/// WP5.3): it covers the page (which stays mounted underneath), hides the
/// player bar and the pane, and keeps the chrome; navigating to a destination
/// closes it.
library;

import 'dart:async';

import 'package:azurose/app/shell/desktop_mini_player_surface.dart';
import 'package:azurose/app/shell/desktop_top_nav.dart';
import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/restored_dialog.dart';
import 'package:azurose/features/library/presentation/widgets/missing_tracks_banner.dart';
import 'package:azurose/features/settings/presentation/widgets/lyrics_batch_banner.dart';
import 'package:azurose/app/shell/scan_banner.dart';
import 'package:azurose/app/shell/shell_navigation.dart';
import 'package:azurose/app/shell/system_back_scope.dart';
import 'package:azurose/app/shell/title_bar_settings.dart';
import 'package:azurose/app/shell/supporting_pane.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/player/presentation/widgets/player_overflow_menu.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The composition shell around every destination.
class AppShell extends ConsumerStatefulWidget {
  const AppShell({required this.location, required this.child, super.key});

  /// The current location, used to highlight the destination.
  final String location;

  /// The routed page.
  final Widget child;

  @override
  ConsumerState<AppShell> createState() => _AppShellState();
}

class _AppShellState extends ConsumerState<AppShell> {
  /// The restored-from-backup dialog flow (§8.4, WP5.13; extracted to
  /// `restored_dialog.dart` for the size limit, review round 1).
  late final RestoredDialogFlow _restoredDialog = RestoredDialogFlow(ref);

  void _onPaneKey(SupportingPaneTab tab) => paneKeyAction(context, ref, tab);

  /// Cover tap / overflow "Full player" (UX-D7; `shell_navigation.dart`).
  void _openFullPlayer() => openFullPlayerAction(context, ref);

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ProjectionState projection = ref.watch(projectionProvider);
    // Restored-from-backup (§8.4): checked on every build; the flow's
    // guards keep it one-time per session.
    _restoredDialog.maybeShow(
      context,
      projection.snapshot?.libraryMeta.restoredFromBackup ?? false,
      mounted: () => mounted,
      onRescan: () =>
          ref.read(libraryPlaybackProvider).rescanLibrary().ignore(),
    );
    // The bridge stream broke or the engine crashed: one official state
    // surface with a retry (which re-subscribes; every subscription starts
    // with a fresh snapshot). A clean shutdown is `engineStopped`, not a
    // failure, and the app is about to exit.
    if (projection.status == ProjectionStatus.stopped) {
      // The engine stopped before a snapshot arrived: there is nothing to
      // draw while the shutdown observer closes the process.
      return const Scaffold(body: SizedBox.shrink());
    }
    if (projection.status == ProjectionStatus.failed) {
      return Scaffold(
        body: StateMessage(
          icon: AzuroseIcons.close,
          title: l10n.engineDisconnected,
          body: l10n.engineDisconnectedHint,
          actionLabel: l10n.libraryRetry,
          onAction: () => ref.read(projectionProvider.notifier).reconnect(),
        ),
      );
    }
    final bool ytmEnabled = ref.watch(ytmEnabledProvider);
    final int selected = destinationIndexFor(
      widget.location,
      ytmEnabled: ytmEnabled,
    );
    final double width = MediaQuery.sizeOf(context).width;
    final PlatformCapabilities capabilities = ref.watch(capabilitiesProvider);
    final bool isDesktop = capabilities.isDesktop;
    final bool supportsMiniPlayer = capabilities.supportsMiniPlayerWindow;
    // WP5.20b (S12, D-30): the desktop mini player replaces the whole shell
    // chrome with the compact card surface; the runner has shrunk the window.
    if (supportsMiniPlayer && ref.watch(miniPlayerModeProvider)) {
      return const DesktopMiniPlayerSurface();
    }

    final SupportingPaneState pane = ref.watch(supportingPaneProvider);
    final FullPlayerState fullPlayer = ref.watch(fullPlayerProvider);
    // The wide layer (UX-D7): only Expanded/Large render it (the one
    // predicate, review round 1); narrowed below 840 dp the page and bar
    // simply come back (the layer state is kept, widening restores it).
    final bool layerVisible = fullPlayerLayerVisible(fullPlayer, width);
    // §2.2 pane rule: inline while the content keeps ≥ 480 dp. Touch shells
    // keep the 80 dp rail (80 + 360 + 480 = 920 dp); the desktop horizontal
    // top bar (D-33, WP5.22) has no rail, so the 360 dp pane fits inline from
    // 840 dp (360 + 480) with an overlay side sheet below that.
    final double paneInlineWidth = isDesktop ? 840 : 920;
    final bool paneInline =
        pane.isOpen && width >= paneInlineWidth && !layerVisible;
    final bool paneOverlay =
        pane.isOpen && width >= 840 && width < paneInlineWidth && !layerVisible;

    // The body is always this Stack (review WP5.1 I6): the modal pane
    // overlays only the content area — below the title bar, above the
    // player bar — so window controls and transport stay hit-testable, and
    // the page's element (the Row below) never remounts when the overlay
    // opens or closes.
    final Widget body = Stack(
      children: <Widget>[
        Row(
          children: <Widget>[
            // The page stays mounted under the layer (its scroll/tab
            // state survives opening the player); §7.3 rule 5 stops its
            // tickers while hidden, and focus/semantics leave with it so
            // Tab cannot reach the covered page (review round 1, fix 7).
            Expanded(
              child: TickerMode(
                enabled: !layerVisible,
                child: ExcludeSemantics(
                  excluding: layerVisible,
                  child: ExcludeFocus(
                    excluding: layerVisible,
                    child: widget.child,
                  ),
                ),
              ),
            ),
            if (paneInline) const SupportingPane(),
          ],
        ),
        if (layerVisible) const Positioned.fill(child: FullPlayerLayer()),
        if (paneOverlay)
          Positioned.fill(
            child: Stack(
              children: <Widget>[
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () =>
                      ref.read(supportingPaneProvider.notifier).close(),
                  child: SizedBox.expand(
                    child: ColoredBox(
                      color: Theme.of(context).colorScheme.scrim
                          .withValues(alpha: 0.32),
                    ),
                  ),
                ),
                const Align(
                  alignment: Alignment.centerRight,
                  child: SupportingPane(elevation: 8),
                ),
              ],
            ),
          ),
      ],
    );

    final Widget scaffold = AdaptiveScaffold(
      destinations: buildDestinations(l10n, ytmEnabled: ytmEnabled),
      // Desktop keeps Search in the title bar only and drops it from the rail
      // (highlighting nothing on /search). Non-desktop (mobile/tablet ≥ 600 dp
      // without TitleBar) keeps all five destinations on its rail.
      railDestinations: isDesktop
          ? buildRailDestinations(l10n, ytmEnabled: ytmEnabled)
          : null,
      railSelectedIndex: isDesktop
          ? railDestinationIndexFor(widget.location, ytmEnabled: ytmEnabled)
          : null,
      selectedIndex: selected,
      onDestinationSelected: (int index) {
        ref.read(fullPlayerProvider.notifier).closeLayer();
        context.go(destinationPathsFor(ytmEnabled: ytmEnabled)[index]);
      },
      onRailDestinationSelected: isDesktop
          ? (int index) {
              ref.read(fullPlayerProvider.notifier).closeLayer();
              context.go(
                railDestinationPathsFor(ytmEnabled: ytmEnabled)[index],
              );
            }
          : null,
      // Desktop replaces the left rail with the horizontal top bar (D-33);
      // touch platforms keep their adaptive rail above the compact class.
      useRail: !isDesktop,
      // Fixed compact rail: never extended, and no hamburger toggle.
      railCollapsed: true,
      showRailToggle: false,
      // WP6.5/WP9.7: edge-to-edge safe area for every shell surface. The top
      // inset covers the status bar / notch on Android and iOS. On compact
      // widths the NavigationBar handles the bottom inset itself; on iPad
      // (rail layout) the page content takes it only when no PlayerBar is
      // showing (the bar has its own SafeArea, so both would double it); the
      // wide full-player layer replaces the player bar so it takes the bottom
      // inset itself.
      body: SafeArea(
        top: true,
        bottom:
            layerVisible ||
            (capabilities.isIos &&
                width >= 600 &&
                projection.snapshot?.playback.current == null),
        left: true,
        right: true,
        child: body,
      ),
      // The player bar hides while the wide layer shows (§4.7).
      bottomBar: layerVisible
          ? null
          : PlayerBar(
              onCoverTap: _openFullPlayer,
              onQueuePressed: () => _onPaneKey(SupportingPaneTab.upNext),
              onLyricsPressed: () => _onPaneKey(SupportingPaneTab.lyrics),
              queueActive: pane.isOpen && pane.tab == SupportingPaneTab.upNext,
              lyricsActive: pane.isOpen && pane.tab == SupportingPaneTab.lyrics,
            ),
    );

    final Widget content = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (isDesktop)
          width >= 600
              ? DesktopTopNav(
                  location: widget.location,
                  ytmEnabled: ytmEnabled,
                  showWindowButtons: ref.watch(
                    titleBarWindowButtonsProvider,
                  ),
                  isSearchActive:
                      widget.location == '/search' ||
                      widget.location.startsWith('/search/'),
                )
              : TitleBar(
                  showWindowButtons: ref.watch(titleBarWindowButtonsProvider),
                  showSearchField: false,
                  isSearchActive:
                      widget.location == '/search' ||
                      widget.location.startsWith('/search/'),
                ),
        // §8.4 global state: the non-blocking scan banner rides above every
        // destination (and never in the player bar).
        const ScanBanner(),
        // O9 (GAP-E5): the missing-files banner is non-blocking and sits beside the scan banner.
        const MissingTracksBanner(),
        // O6: a running lyrics batch keeps its progress visible after the dialog closes.
        const LyricsBatchBanner(),
        Expanded(child: scaffold),
      ],
    );

    // The one snackbar host lives at the app root (fix 3, round 2).
    // WP5.20b: the shell owns the mini-player toggle; the overflow menu lives
    // in the player feature, so it receives the callback through its scope
    // rather than importing app/ (§3.8 rule 1).
    if (!supportsMiniPlayer) {
      return SystemBackScope(location: widget.location, child: content);
    }
    return PlayerOverflowMenu.provideMiniPlayerToggle(
      onToggle: () =>
          ref.read(miniPlayerModeProvider.notifier).toggle().ignore(),
      child: SystemBackScope(location: widget.location, child: content),
    );
  }
}
