/// The one snackbar host, above the Navigator (WP5.3 review round 2,
/// fix 3).
///
/// Round 1 mounted a host in the shell and another on the `/player`
/// route; both listened to the one snackbar queue, and closing the
/// player while an Undo bar showed made the route host's dispose
/// complete the message synchronously into the shell host's `setState`
/// while the tree was locked — exception, Undo lost. One host at the
/// composition root (the `MaterialApp.builder`, around `AppShortcuts`)
/// serves every route; the inset follows the shell's old rule (above
/// the player bar / mini player, §10.4 rule 2; above the route's strip
/// on `/player`).
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/scan_banner.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/core/actions/snackbar_host.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/presentation/widgets/missing_tracks_banner.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/settings/presentation/widgets/lyrics_batch_banner.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// Hosts [ActionSnackBarHost] once for the whole app.
class AppSnackBarHost extends ConsumerStatefulWidget {
  const AppSnackBarHost({required this.child, super.key});

  final Widget child;

  @override
  ConsumerState<AppSnackBarHost> createState() => _AppSnackBarHostState();
}

class _AppSnackBarHostState extends ConsumerState<AppSnackBarHost> {
  bool _routeRebuildQueued = false;
  late final GoRouter _router;

  @override
  void initState() {
    super.initState();
    _router = ref.read(routerProvider);
    // The delegate notifies during the initial route restore, while the
    // tree is building — a direct ListenableBuilder/setState there
    // crashed every pump (round 2). Defer to post-frame instead.
    _router.routerDelegate.addListener(_onRouteChange);
  }

  @override
  void dispose() {
    // No `ref` here: Riverpod forbids it once unmounting.
    _router.routerDelegate.removeListener(_onRouteChange);
    super.dispose();
  }

  void _onRouteChange() {
    if (_routeRebuildQueued) {
      return;
    }
    _routeRebuildQueued = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _routeRebuildQueued = false;
      if (mounted) {
        setState(() {});
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final double width = MediaQuery.sizeOf(context).width;
    final bool hasTrack = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current != null,
      ),
    );
    // A pushed route leaves `uri.path` at the page underneath; the top
    // match's location is the player (same rule as the shortcuts).
    final GoRouter router = ref.watch(routerProvider);
    final matches = router.routerDelegate.currentConfiguration.matches;
    final bool onPlayerRoute =
        matches.isNotEmpty &&
        matches.last.matchedLocation == PlayerRoutes.fullPlayer;
    final bool isDesktop = ref.watch(capabilitiesProvider).isDesktop;
    final bool paneOpen = ref.watch(
      supportingPaneProvider.select((SupportingPaneState s) => s.isOpen),
    );
    final bool layerVisible = fullPlayerLayerVisible(
      ref.watch(fullPlayerProvider),
      width,
    );
    final double paneInlineWidth = isDesktop ? 840 : 920;
    final bool paneInline =
        paneOpen && width >= paneInlineWidth && !layerVisible && !onPlayerRoute;
    final double bottomInset = onPlayerRoute
        ? (width < 600 ? 72 : 96)
        : width < 600
        ? (hasTrack ? 152 : 88)
        : (hasTrack ? 104 : 16);
    final double rightInset = paneInline ? 364 : 16;
    final bool showScan = ref.watch(
      projectionProvider.select(
        (ProjectionState s) =>
            s.scanProgress != null || s.scanFinishedCancelled != null,
      ),
    );
    final bool showMissing = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => (s.missingTracks?.count ?? 0) > 0,
      ),
    );
    final bool showLyricsBatch = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.lyricsBatchProgress != null,
      ),
    );
    final List<Widget> notices = <Widget>[
      if (showMissing) MissingTracksBanner(navigatorKey: appNavigatorKey),
      if (showLyricsBatch) LyricsBatchBanner(navigatorKey: appNavigatorKey),
      if (showScan) const ScanBanner(),
    ];
    return ActionSnackBarHost(
      bottomInset: bottomInset,
      rightInset: rightInset,
      floatingNotices: notices,
      child: widget.child,
    );
  }
}
