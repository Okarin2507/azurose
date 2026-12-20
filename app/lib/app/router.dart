/// Every route in one place (O-16, UX_SPEC §2.3).
///
/// Top-level destinations are siblings inside the shell and switch with an
/// expressive fade + subtle rise (`_shellPage`), snapping instantly when
/// `MediaQuery.disableAnimations` is true. Detail sub-routes keep the default
/// transition. Album and
/// artist keys contain U+001F, so `LibraryRoutes` percent-encodes them exactly once when it builds
/// a location; go_router 18 decodes each path parameter exactly once while matching, so the page
/// receives the original key and must not decode it again. Unknown locations fall back to Library
/// (the back rule's step 3) instead of an error screen.
library;

import 'package:azurose/app/shell/app_shell.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/app/shell/title_bar_settings.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/onboarding/application/onboarding_controller.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:material_ui/material_ui.dart' show MaterialPage, Theme;
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// Top-level shell pages switch with an expressive fade + subtle 8 dp rise
/// (~200 ms). When animations are disabled the transition is zero-duration
/// and returns the child directly.
Page<void> _shellPage(
  BuildContext context,
  GoRouterState state,
  Widget child,
) {
  final bool disabled = MediaQuery.disableAnimationsOf(context);
  final Duration duration = disabled
      ? Duration.zero
      : const Duration(milliseconds: 200);
  return CustomTransitionPage<void>(
    key: state.pageKey,
    name: state.name ?? state.path,
    restorationId: state.pageKey.value,
    transitionDuration: duration,
    reverseTransitionDuration: duration,
    transitionsBuilder:
        (
          BuildContext context,
          Animation<double> animation,
          Animation<double> secondaryAnimation,
          Widget child,
        ) {
          if (disabled || MediaQuery.disableAnimationsOf(context)) {
            return child;
          }
          return _ShellPageTransition(animation: animation, child: child);
        },
    child: child,
  );
}

/// Manages a disposed [CurvedAnimation] for [_shellPage] so repeated calls to
/// `transitionsBuilder` never leak status listeners on the route's animation.
class _ShellPageTransition extends StatefulWidget {
  const _ShellPageTransition({required this.animation, required this.child});

  final Animation<double> animation;
  final Widget child;

  @override
  State<_ShellPageTransition> createState() => _ShellPageTransitionState();
}

class _ShellPageTransitionState extends State<_ShellPageTransition> {
  CurvedAnimation? _curved;

  void _rebuildCurve(BuildContext context) {
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    final CurvedAnimation? existing = _curved;
    if (existing != null &&
        identical(existing.parent, widget.animation) &&
        existing.curve == motion.emphasizedDecelerate &&
        existing.reverseCurve == motion.emphasizedAccelerate) {
      return;
    }
    existing?.dispose();
    _curved = CurvedAnimation(
      parent: widget.animation,
      curve: motion.emphasizedDecelerate,
      reverseCurve: motion.emphasizedAccelerate,
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _rebuildCurve(context);
  }

  @override
  void didUpdateWidget(covariant _ShellPageTransition oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.animation, widget.animation)) {
      _rebuildCurve(context);
    }
  }

  @override
  void dispose() {
    _curved?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final CurvedAnimation curved = _curved!;
    return FadeTransition(
      opacity: curved,
      child: AnimatedBuilder(
        animation: curved,
        child: widget.child,
        builder: (BuildContext context, Widget? child) => Transform.translate(
          offset: Offset(0, 8 * (1 - curved.value)),
          child: child,
        ),
      ),
    );
  }
}

/// The root navigator key. The shutdown observer (which lives above `MaterialApp`)
/// shows the close-to-tray prompt through it (WP5.8).
final GlobalKey<NavigatorState> appNavigatorKey = GlobalKey<NavigatorState>(
  debugLabel: 'appNavigator',
);

/// The app router (one instance; disposed with the provider container).
final Provider<GoRouter> routerProvider = Provider<GoRouter>((Ref ref) {
  final GoRouter router = GoRouter(
    navigatorKey: appNavigatorKey,
    initialLocation: LibraryRoutes.library,
    routes: <RouteBase>[
      ShellRoute(
        builder: (BuildContext context, GoRouterState state, Widget child) =>
            AppShell(location: state.uri.path, child: child),
        routes: <RouteBase>[
          GoRoute(
            path: LibraryRoutes.library,
            pageBuilder: (BuildContext context, GoRouterState state) =>
                _shellPage(
                  context,
                  state,
                  LibraryPage(
                    initialTab: state.uri.queryParameters['tab'],
                  ),
                ),
            routes: <RouteBase>[
              GoRoute(
                path: 'artists/:key',
                builder: (BuildContext context, GoRouterState state) =>
                    ArtistDetailPage(
                      artistKey: state.pathParameters['key'] ?? '',
                    ),
              ),
              GoRoute(
                path: 'albums/:key',
                // go_router already ran `Uri.decodeComponent` on the matched segment; decoding
                // again would turn a literal `%25` into `%` and a `%` into an error (I9).
                builder: (BuildContext context, GoRouterState state) =>
                    AlbumDetailPage(
                      albumKey: state.pathParameters['key'] ?? '',
                    ),
              ),
            ],
          ),
          GoRoute(
            path: PlaylistsRoutes.playlists,
            pageBuilder: (BuildContext context, GoRouterState state) =>
                _shellPage(context, state, const PlaylistsPage()),
            routes: <RouteBase>[
              GoRoute(
                path: 'liked',
                builder: (BuildContext context, GoRouterState state) =>
                    const PlaylistDetailPage(playlist: PlaylistRef.liked()),
              ),
              GoRoute(
                path: 'custom/:id',
                redirect: (BuildContext context, GoRouterState state) =>
                    int.tryParse(state.pathParameters['id'] ?? '') == null
                    ? PlaylistsRoutes.playlists
                    : null,
                builder: (BuildContext context, GoRouterState state) =>
                    PlaylistDetailPage(
                      playlist: PlaylistRef.custom(
                        int.parse(state.pathParameters['id']!),
                      ),
                    ),
              ),
              GoRoute(
                path: 'smart/:id',
                redirect: (BuildContext context, GoRouterState state) =>
                    int.tryParse(state.pathParameters['id'] ?? '') == null
                    ? PlaylistsRoutes.playlists
                    : null,
                builder: (BuildContext context, GoRouterState state) =>
                    PlaylistDetailPage(
                      playlist: PlaylistRef.smart(
                        int.parse(state.pathParameters['id']!),
                      ),
                    ),
              ),
              // Pre-WP5.18 links (`/playlists/7`) redirect to the custom route.
              GoRoute(
                path: ':id',
                redirect: (BuildContext context, GoRouterState state) {
                  final int? id = int.tryParse(
                    state.pathParameters['id'] ?? '',
                  );
                  return id == null
                      ? PlaylistsRoutes.playlists
                      : PlaylistsRoutes.custom(id);
                },
              ),
            ],
          ),
          GoRoute(
            path: SearchRoutes.search,
            pageBuilder: (BuildContext context, GoRouterState state) =>
                _shellPage(context, state, const SearchPage()),
          ),
          GoRoute(
            path: StatsRoutes.stats,
            pageBuilder: (BuildContext context, GoRouterState state) =>
                _shellPage(context, state, const StatsPage()),
          ),
          GoRoute(
            path: YtmRoutes.ytm,
            pageBuilder: (BuildContext context, GoRouterState state) =>
                _shellPage(context, state, const YtmPage()),
            routes: <RouteBase>[
              GoRoute(
                path: 'collection/:browseId',
                builder: (BuildContext context, GoRouterState state) =>
                    YtmCollectionDetailPage(
                      browseId: state.pathParameters['browseId'] ?? '',
                      kind: YtmCollectionKind.fromQuery(
                        state.uri.queryParameters['kind'],
                        browseId: state.pathParameters['browseId'],
                      ),
                      title: state.uri.queryParameters['title'],
                    ),
              ),
              GoRoute(
                path: 'artist/:browseId',
                builder: (BuildContext context, GoRouterState state) =>
                    YtmArtistDetailPage(
                      browseId: state.pathParameters['browseId'] ?? '',
                      name: state.uri.queryParameters['name'],
                    ),
              ),
            ],
          ),
          GoRoute(
            path: SettingsRoutes.settings,
            pageBuilder: (BuildContext context, GoRouterState state) =>
                _shellPage(context, state, const SettingsPage()),
            routes: <RouteBase>[
              GoRoute(
                path: ':group',
                builder: (BuildContext context, GoRouterState state) =>
                    SettingsPage(group: state.pathParameters['group']),
              ),
            ],
          ),
        ],
      ),
      // S15 (WP5.7): the recap story as a fullscreen dialog page on every size
      // class (UX_SPEC §4.9), outside the shell so it covers the whole window;
      // an unknown segment lands on the not-found state inside the story.
      GoRoute(
        path: '/stats/recap/:period',
        pageBuilder: (BuildContext context, GoRouterState state) {
          final period = RecapPeriod.fromRouteSegment(
            state.pathParameters['period'] ?? '',
          );
          final bool fromDue = state.uri.queryParameters['fromDue'] == '1';
          return MaterialPage(
            fullscreenDialog: true,
            child: period == null
                ? const RecapNotFoundPage()
                : RecapPage(period: period, fromDue: fromDue),
          );
        },
      ),
      // S11 on compact: the full player is a route, not a layer. The
      // router (app layer) injects the desktop title bar — drag area and
      // window buttons — because the borderless window has no other
      // chrome on this route, and features may not import `app/`
      // (WP5.3 review round 1). No search field: the shell's own title
      // bar is still in the tree under the pushed route.
      GoRoute(
        path: PlayerRoutes.fullPlayer,
        builder: (BuildContext context, GoRouterState state) => Consumer(
          builder: (BuildContext context, WidgetRef ref, Widget? child) =>
              FullPlayerPage(
                titleBar: ref.watch(capabilitiesProvider).isDesktop
                    ? TitleBar(
                        showWindowButtons: ref.watch(
                          titleBarWindowButtonsProvider,
                        ),
                        showSearchField: false,
                      )
                    : null,
              ),
        ),
      ),
      // S16: onboarding is a bare full screen, outside the shell's chrome.
      GoRoute(
        path: OnboardingRoutes.onboarding,
        builder: (BuildContext context, GoRouterState state) =>
            const OnboardingPage(),
      ),
    ],
    // A stale link must not show a crash: the back rule sends top-level misses to Library.
    onException: (BuildContext context, GoRouterState state, GoRouter router) =>
        router.go(LibraryRoutes.library),
    // First run (UX_SPEC §4.10 S16): while onboarding is required every
    // location is the welcome screen; once it ends (folders chosen or
    // skipped) the welcome route lands in Library. This redirect covers
    // manual navigation; the listen below covers the requirement flipping
    // while the user stays on one location (the first snapshot arriving,
    // a folder pick finishing, Skip).
    redirect: (BuildContext context, GoRouterState state) {
      final bool required = ref.read(onboardingRequiredProvider);
      final bool onWelcome = state.uri.path == OnboardingRoutes.onboarding;
      if (required && !onWelcome) {
        return OnboardingRoutes.onboarding;
      }
      if (!required && onWelcome) {
        return LibraryRoutes.library;
      }
      return null;
    },
  );
  // WP5.3 review round 1 (fix 5): any navigation that is not the player
  // route closes the wide layer — including navigations made while the
  // shell sits under a *pushed* `/player` (its Audio button → Settings),
  // which no shell-side hook can see. Note a pushed route leaves
  // `uri.path` at the page underneath, so `lastPath` tracks the uri,
  // and player-originated navigations are exempted (the wide handoff
  // pops home and opens the layer there; explicit closes in the audio
  // actions cover player→Settings). Same-location `go` calls fire no
  // notification; handlers close the layer explicitly for those.
  String lastPath = router.routerDelegate.currentConfiguration.uri.path;
  void closeLayerOnNavigation() {
    final String path = router.routerDelegate.currentConfiguration.uri.path;
    // Navigations *from* the player route keep the layer state: the
    // wide-route handoff pops into the shell and opens the layer there,
    // and explicit same-action closes (Audio button, Ctrl+F,
    // destinations) cover player→Settings/Search. Every other
    // navigation away closes it.
    final bool fromPlayer = lastPath == PlayerRoutes.fullPlayer;
    lastPath = path;
    if (!fromPlayer &&
        path != PlayerRoutes.fullPlayer &&
        ref.read(fullPlayerProvider).layerOpen) {
      ref.read(fullPlayerProvider.notifier).closeLayer();
    }
  }

  router.routerDelegate.addListener(closeLayerOnNavigation);
  ref.onDispose(
    () => router.routerDelegate.removeListener(closeLayerOnNavigation),
  );

  ref.listen<bool>(onboardingRequiredProvider, (bool? previous, bool next) {
    final String current = router.routerDelegate.currentConfiguration.uri.path;
    if (next && current != OnboardingRoutes.onboarding) {
      router.go(OnboardingRoutes.onboarding);
    } else if (!next && current == OnboardingRoutes.onboarding) {
      router.go(LibraryRoutes.library);
    }
  });
  ref.onDispose(router.dispose);
  return router;
}, name: 'router');
