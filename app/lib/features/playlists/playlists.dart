/// Playlists' public surface: its routes and entry widgets only.
library;

export 'package:azurose/features/playlists/presentation/pages/playlist_detail_page.dart';
export 'package:azurose/features/playlists/presentation/pages/playlists_page.dart';
export 'package:azurose/features/playlists/presentation/widgets/add_to_playlist_dialog.dart';

/// Playlists' routes (UX_SPEC §3.1 S5/S6).
abstract final class PlaylistsRoutes {
  /// The playlist master list.
  static const String playlists = '/playlists';

  /// Playlist detail (`id` is the engine's numeric id).
  static String playlist(int id) => '/playlists/$id';
}
