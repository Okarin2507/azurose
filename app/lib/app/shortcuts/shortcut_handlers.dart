/// The actions behind the global keyboard map (UX_SPEC §9, WP5.3 review
/// round 1): navigation, search focus, the pane/full-player toggles and
/// the one-layer-at-a-time close. Extracted from `app_shortcuts.dart` so
/// the bindings and the wiring stay readable at the §3.8 size limits.
///
/// Full-player rules (fixes 3–5, 9): the current route is checked before
/// the window width (a widened `/player` route hands off to the layer —
/// see `FullPlayerPage`); layer decisions use the one
/// [fullPlayerLayerVisible] predicate, never `layerOpen` alone; opening
/// the route *pushes* it (close pops back to the page the user was on,
/// system back closes it — §4.7) and never pushes a second copy.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/app/shortcuts/catalogue_shortcut_handlers.dart';
import 'package:azurose/core/actions/focus_guards.dart';
import 'package:azurose/core/actions/undo_coordinator.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/library_tab_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/application/ytm_video_panel_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/shortcuts_dialog.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// Keyboard-map handlers bound to one `AppShortcuts` element.
final class ShortcutHandlers {
  ShortcutHandlers(this._context, this._ref);

  /// Volume step count: iced's `step_volume` moves in 1/15ths.
  static const int _volumeSteps = 15;

  final BuildContext _context;
  final WidgetRef _ref;

  GoRouter get _router => _ref.read(routerProvider);

  double get _width => MediaQuery.sizeOf(_context).width;

  String get _currentPath =>
      _router.routerDelegate.currentConfiguration.uri.path;

  /// On the player route: the top match's location, not `uri.path` —
  /// a *pushed* route leaves `uri.path` at the page underneath (fix 9).
  bool get _onPlayerRoute {
    final matches = _router.routerDelegate.currentConfiguration.matches;
    if (matches.isNotEmpty &&
        matches.last.matchedLocation == PlayerRoutes.fullPlayer) {
      return true;
    }
    return _currentPath == PlayerRoutes.fullPlayer;
  }

  bool get _layerVisible =>
      fullPlayerLayerVisible(_ref.read(fullPlayerProvider), _width);

  /// The pane only renders at ≥ 840 dp (inline ≥ 920, overlay below);
  /// a pane left open by narrowing is hidden state and must not take
  /// the first Esc/Alt+← (round 2 nit).
  bool get _paneVisible =>
      _ref.read(supportingPaneProvider).isOpen && _width >= 840;

  /// Closes the wide layer (explicit same-location navigations: the
  /// router listener in `router.dart` cannot see a `go` to the path the
  /// router is already on — fix 5).
  void _closeLayerExplicitly() =>
      _ref.read(fullPlayerProvider.notifier).closeLayer();

  /// Pushes the full-player route (fix 9); never a second copy.
  void _pushPlayerRoute() {
    if (!_onPlayerRoute) {
      _router.push(PlayerRoutes.fullPlayer);
    }
  }

  /// Leaves the full-player route: pop to the page underneath, or fall
  /// back to Library for a deep link with nothing to pop.
  void _leavePlayerRoute() {
    if (_router.canPop()) {
      _router.pop();
    } else {
      _router.go('/library');
    }
  }

  /// Ctrl+F / tier-1 `/` (§2.5): go to Search and focus its field.
  void focusSearch() {
    _closeLayerExplicitly();
    _router.go('/search');
    // Medium/wide desktop has exactly one search field — the title bar's.
    // Compact/touch uses the Search page's field (the counter). Review
    // WP5.1 I4: two frames out, so the navigation's own autofocus lands
    // first; the node is captured now and re-checked for attachment.
    final bool titleField =
        _width >= 600 && _ref.read(capabilitiesProvider).isDesktop;
    if (titleField) {
      final FocusNode titleNode = _ref.read(titleSearchFocusProvider);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (_context.mounted &&
              (titleNode.context?.mounted ?? false) &&
              titleNode.enclosingScope != null) {
            titleNode.requestFocus();
          }
        });
      });
    } else {
      _ref.read(searchFocusProvider.notifier).request();
    }
  }

  /// Ctrl+1…5 / Ctrl+, (§9.2). Closes the layer explicitly: going to the
  /// destination already shown changes no location (fix 5). On desktop the
  /// rail order differs from the compact bar (Search lives in the title bar,
  /// and YTM adds a rail item), so chords follow the visible rail.
  void goToDestination(int index) {
    _closeLayerExplicitly();
    final bool ytmEnabled = _ref.read(ytmEnabledProvider);
    final bool desktopRail =
        _width >= 600 && _ref.read(capabilitiesProvider).isDesktop;
    final List<String> paths = desktopRail
        ? railDestinationPathsFor(ytmEnabled: ytmEnabled)
        : destinationPathsFor(ytmEnabled: ytmEnabled);
    final int target = index < 0
        ? 0
        : (index >= paths.length ? paths.length - 1 : index);
    _router.go(paths[target]);
  }

  /// Q / L (§2.4, §9.2): toggle the pane on wide windows, select the
  /// matching tab inside the full player, open the route (pushed) below
  /// wide. The route check comes first (fix 4): on `/player` the width
  /// decides nothing.
  void togglePane(SupportingPaneTab tab) {
    final FullPlayerTab playerTab = tab == SupportingPaneTab.lyrics
        ? FullPlayerTab.lyrics
        : FullPlayerTab.upNext;
    if (_onPlayerRoute) {
      _ref.read(fullPlayerProvider.notifier).selectTab(playerTab);
      return;
    }
    if (_width >= 840) {
      if (_layerVisible) {
        _ref.read(fullPlayerProvider.notifier).selectTab(playerTab);
      } else {
        _ref.read(supportingPaneProvider.notifier).toggle(tab);
      }
    } else {
      _ref.read(fullPlayerProvider.notifier).selectTab(playerTab);
      _pushPlayerRoute();
    }
  }

  /// F (§9.2): toggle the full player — layer on wide windows (UX-D7),
  /// pushed route below them; on the route itself F leaves it (fix 4/9).
  void toggleFullPlayer() {
    if (_onPlayerRoute) {
      _leavePlayerRoute();
      return;
    }
    if (_width >= 840) {
      _ref.read(fullPlayerProvider.notifier).toggleLayer();
    } else {
      _pushPlayerRoute();
    }
  }

  /// T (legacy Cinema mode): enabled only while the wide full player is visible
  /// and showing/loading a music video.
  bool videoPanelToggleEnabled() {
    if (inMiniPlayerMode || !shellHasFocus()) {
      return false;
    }
    if (!_layerVisible && !(_onPlayerRoute && _width >= 840)) {
      return false;
    }
    final YtmVideoInfo video = _ref.read(projectionProvider).ytmVideo;
    return video.shown || video.loading;
  }

  /// Toggles the Lyrics & Queue side panel in Video mode.
  void toggleVideoPanel() {
    if (videoPanelToggleEnabled()) {
      _ref.read(ytmVideoPanelProvider.notifier).togglePanel().ignore();
    }
  }

  /// Alt+← (§2.3): close the top layer first, then pop a detail route,
  /// then go to Library, then nothing on desktop.
  void back() {
    if (_layerVisible) {
      _ref.read(fullPlayerProvider.notifier).closeLayer();
    } else if (_paneVisible) {
      _ref.read(supportingPaneProvider.notifier).close();
    } else if (_router.canPop()) {
      _router.pop();
    } else if (_currentPath != '/library') {
      _router.go('/library');
    }
  }

  /// Ctrl+M (S12, D-30): desktop-only; disabled during onboarding, text fields
  /// and modals.
  bool miniPlayerEnabled() =>
      _ref.read(capabilitiesProvider).supportsMiniPlayerWindow &&
      _currentPath != OnboardingRoutes.onboarding &&
      notInTextField() &&
      !modalLayerOpen();

  /// Ctrl+M toggles the desktop mini-player mode.
  void toggleMiniPlayer() {
    if (miniPlayerEnabled()) {
      _ref.read(miniPlayerModeProvider.notifier).toggle().ignore();
    }
  }

  /// Whether the compact desktop mini-player card is currently active.
  bool get inMiniPlayerMode => _ref.read(miniPlayerModeProvider);

  /// Esc (§2.3): enabled only when a closable layer is showing (mini player,
  /// visible layer, open pane or player route) and no modal sits above it.
  bool closeTopLayerEnabled() {
    if (!notInTextField() || modalLayerOpen()) {
      return false;
    }
    return inMiniPlayerMode || _layerVisible || _paneVisible || _onPlayerRoute;
  }

  /// `?` opens the O10 sheet; a text field keeps its `?`, and an open modal layer keeps
  /// its own keys (the guard in the action is the same rule as tier 1).
  bool showShortcutsEnabled() =>
      !inMiniPlayerMode && notInTextField() && !modalLayerOpen();

  void showShortcuts() {
    // The handler's own context sits above the Navigator (`AppShortcuts`
    // wraps it), so the sheet opens through the router's navigator key.
    final BuildContext? navigatorContext = appNavigatorKey.currentContext;
    if (navigatorContext != null) {
      showShortcutsDialog(navigatorContext);
    }
  }

  /// Alt+1 … Alt+3 (§9.2): switch the Library tab through the shared request,
  /// only on the Library destination itself — never on a detail route or the
  /// full-player route.
  void goToLibraryTab(int index) {
    if (_onPlayerRoute || _currentPath != LibraryRoutes.library) {
      return;
    }
    _closeLayerExplicitly();
    _ref.read(libraryTabProvider.notifier).select(index);
  }

  /// M (§9.2): mute without losing the volume level.
  void toggleMute() =>
      _ref.read(playerControllerProvider).toggleMute().ignore();

  /// ↑ / ↓, K / J and their Ctrl chords (§9.2): one 1/15 step like the iced app.
  void stepVolume(int direction) {
    final AppSnapshot? snapshot = _ref.read(snapshotProvider);
    final double current = snapshot?.audio.volume ?? 0;
    final double target =
        ((current * _volumeSteps).round() + direction) / _volumeSteps;
    _ref
        .read(playerControllerProvider)
        .setVolume(target.clamp(0, 1).toDouble())
        .ignore();
  }

  /// Ctrl+S (§9.2): toggle shuffle.
  void toggleShuffle() =>
      _ref.read(playerControllerProvider).toggleShuffle().ignore();

  /// Ctrl+R (§9.2): cycle Off → All → One.
  void cycleRepeat() =>
      _ref.read(playerControllerProvider).cycleRepeat().ignore();

  /// F5 (§9.2): rescan the configured music folders.
  void rescanLibrary() =>
      _ref.read(libraryPlaybackProvider).rescanLibrary().ignore();

  /// Ctrl+Z (§9.2): only while the engine's undo slot is live and no text
  /// field or modal layer owns the key.
  bool undoEnabled() =>
      notInTextField() &&
      !modalLayerOpen() &&
      _ref.read(undoCoordinatorProvider).canUndo;

  void undo() => _ref.read(undoCoordinatorProvider).undoLast().ignore();

  /// The §9.3 catalogue chords, acting on the current track when no focused
  /// row or card consumed the key (WP5.15b).
  late final CatalogueShortcutHandlers catalogue = CatalogueShortcutHandlers(
    _ref,
  );

  Future<void>? _quitFuture;

  /// Ctrl+Q (§9.2): send the clean shutdown command; the shutdown observer
  /// exits once the engine reports `ShutdownComplete`, like the title-bar close.
  void quit() {
    _quitFuture ??= _quit().whenComplete(() => _quitFuture = null);
  }

  Future<void> _quit() async {
    try {
      await _ref.read(miniPlayerModeProvider.notifier).exit(awaitPersist: true);
      await _ref.read(bridgeProvider).shutdown();
    } on Object catch (error) {
      debugPrint('ShortcutHandlers.quit failed: $error');
    }
  }

  /// Esc closes one transient layer and never switches destination — except
  /// the full-player route (exits to Library); mini returns to the main window.
  void closeTopLayer() {
    if (inMiniPlayerMode) {
      _ref.read(miniPlayerModeProvider.notifier).exit().ignore();
    } else if (_layerVisible) {
      _ref.read(fullPlayerProvider.notifier).closeLayer();
    } else if (_paneVisible) {
      _ref.read(supportingPaneProvider.notifier).close();
    } else if (_onPlayerRoute) {
      _leavePlayerRoute();
    }
  }
}
