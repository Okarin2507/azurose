/// Playlists' public surface: its routes, entry widgets and the detail identity only.
library;

export 'package:azurose/features/playlists/application/playlist_detail_state.dart'
    show PlaylistDetailKind, PlaylistRef;
export 'package:azurose/features/playlists/presentation/pages/playlist_detail_page.dart';
export 'package:azurose/features/playlists/presentation/pages/playlists_page.dart';
export 'package:azurose/features/playlists/presentation/widgets/add_to_playlist_dialog.dart';

/// Playlists' routes (UX_SPEC §3.1 S5/S6).
abstract final class PlaylistsRoutes {
  /// The playlist master list.
  static const String playlists = '/playlists';

  /// Favorites detail (S6).
  static const String liked = '/playlists/liked';

  /// Custom playlist detail (`id` is the engine's numeric id).
  static String custom(int id) => '/playlists/custom/$id';

  /// Smart playlist detail (`id` is the engine's numeric id).
  static String smart(int id) => '/playlists/smart/$id';

  /// The detail location for [id]; a smart hit opens the smart route.
  static String playlist(int id, {bool smart = false}) =>
      smart ? PlaylistsRoutes.smart(id) : PlaylistsRoutes.custom(id);
}
