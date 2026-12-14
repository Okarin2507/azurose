/// Every route in one place (O-16, UX_SPEC §2.3).
///
/// Top-level destinations are siblings inside the shell; detail screens are children. Album and
/// artist keys contain U+001F, so `LibraryRoutes` percent-encodes them exactly once when it builds
/// a location; go_router 18 decodes each path parameter exactly once while matching, so the page
/// receives the original key and must not decode it again. Unknown locations fall back to Library
/// (the back rule's step 3) instead of an error screen.
library;

import 'package:azurose/app/shell/app_shell.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/onboarding/application/onboarding_controller.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:material_ui/material_ui.dart' show MaterialPage;
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// The app router (one instance; disposed with the provider container).
final Provider<GoRouter> routerProvider = Provider<GoRouter>((Ref ref) {
  final GoRouter router = GoRouter(
    initialLocation: LibraryRoutes.library,
    routes: <RouteBase>[
      ShellRoute(
        builder: (BuildContext context, GoRouterState state, Widget child) =>
            AppShell(location: state.uri.path, child: child),
        routes: <RouteBase>[
          GoRoute(
            path: LibraryRoutes.library,
            builder: (BuildContext context, GoRouterState state) =>
                LibraryPage(initialTab: state.uri.queryParameters['tab']),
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
            builder: (BuildContext context, GoRouterState state) =>
                const PlaylistsPage(),
            routes: <RouteBase>[
              GoRoute(
                path: ':id',
                redirect: (BuildContext context, GoRouterState state) =>
                    int.tryParse(state.pathParameters['id'] ?? '') == null
                    ? PlaylistsRoutes.playlists
                    : null,
                builder: (BuildContext context, GoRouterState state) =>
                    PlaylistDetailPage(
                      playlistId: int.parse(state.pathParameters['id']!),
                    ),
              ),
            ],
          ),
          GoRoute(
            path: SearchRoutes.search,
            builder: (BuildContext context, GoRouterState state) =>
                const SearchPage(),
          ),
          GoRoute(
            path: StatsRoutes.stats,
            builder: (BuildContext context, GoRouterState state) =>
                const StatsPage(),
          ),
          GoRoute(
            path: SettingsRoutes.settings,
            builder: (BuildContext context, GoRouterState state) =>
                const SettingsPage(),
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
      // S11 on compact: the full player is a route, not a layer.
      GoRoute(
        path: PlayerRoutes.fullPlayer,
        builder: (BuildContext context, GoRouterState state) =>
            const FullPlayerPage(),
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
