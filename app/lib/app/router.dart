/// Every route in one place (O-16, UX_SPEC §2.3).
///
/// Top-level destinations are siblings inside the shell; detail screens are children. Album and
/// artist keys contain U+001F, so `LibraryRoutes` percent-encodes them exactly once when it builds
/// a location; go_router 18 decodes each path parameter exactly once while matching, so the page
/// receives the original key and must not decode it again. Unknown locations fall back to Library
/// (the back rule's step 3) instead of an error screen.
library;

import 'package:azurose/app/shell/app_shell.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/stats/stats.dart';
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
      // S11 on compact: the full player is a route, not a layer.
      GoRoute(
        path: PlayerRoutes.fullPlayer,
        builder: (BuildContext context, GoRouterState state) =>
            const FullPlayerPage(),
      ),
    ],
    // A stale link must not show a crash: the back rule sends top-level misses to Library.
    onException: (BuildContext context, GoRouterState state, GoRouter router) =>
        router.go(LibraryRoutes.library),
  );
  ref.onDispose(router.dispose);
  return router;
}, name: 'router');
