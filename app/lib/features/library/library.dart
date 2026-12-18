/// Library's public surface: its routes and entry widgets only (§3.8 Dart rule 1).
library;

export 'package:azurose/features/library/presentation/pages/album_detail_page.dart';
export 'package:azurose/features/library/presentation/pages/artist_detail_page.dart';
export 'package:azurose/features/library/presentation/pages/library_page.dart';
export 'package:azurose/features/library/presentation/widgets/ios_track_support.dart';

/// Library's routes (UX_SPEC §2.3, §3.1).
abstract final class LibraryRoutes {
  /// The Library destination, with the Albums tab selected.
  static const String library = '/library';

  /// The Library destination with one tab selected (`artists`, `tracks`).
  static String libraryTab(String tab) => '/library?tab=$tab';

  /// Album detail; `key` is the opaque album key and is percent-encoded exactly once in the URL.
  static String album(String key) =>
      '/library/albums/${Uri.encodeComponent(key)}';

  /// Artist detail; `key` is the opaque artist key and is percent-encoded exactly once in the URL.
  static String artist(String key) =>
      '/library/artists/${Uri.encodeComponent(key)}';
}
