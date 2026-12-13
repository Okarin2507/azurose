/// The bridge surface, split by domain so each interface file stays small.
///
/// [Bridge] composes the three interfaces; `FrbBridge` implements them and tests implement them
/// with the fake. Every method is async and must not be called from a widget's `build` (§3.8 Dart
/// rule 2): the `application/` layer calls it and the projection store folds the results.
library;

import 'package:azurose/core/bridge/bridge_models.dart';
import 'package:azurose/core/bridge/event_models.dart';
import 'package:azurose/core/bridge/library_models.dart';
import 'package:azurose/core/bridge/track_scope.dart';

/// Engine lifecycle and the attach stream.
abstract interface class EngineBridge {
  /// Starts the engine, or returns the one already running.
  Future<BridgeInfo> init({
    String? appDir,
    bool silentBackend = false,
    List<String> openUris = const [],
  });

  /// The colour preferences and the initial scheme seed, read before the first frame.
  ///
  /// Must not wait for the engine bootstrap (I4): the stored preferences come straight from the
  /// settings file. Changes after startup arrive as events and `settings()`.
  Future<ThemeSetup> themeSetup();

  /// The attach stream: one snapshot item first, then sequenced events already filtered to
  /// `seq > snapshot.seq`; a lagging subscriber gets a resync item carrying a fresh snapshot.
  Stream<ProjectionEvent> events();

  /// Asks for a clean shutdown; `ShutdownComplete` arrives as the last event.
  Future<void> shutdown();
}

/// Paged library queries, filters and the album ReplayGain scan.
abstract interface class LibraryBridge {
  /// One page of the album grid, in `sort`, with the tab's text/chip filter.
  Future<AlbumPage> albumsPage({
    LibrarySort sort = LibrarySort.addedDesc,
    AlbumFilter filter = const AlbumFilter(),
    required int offset,
    required int limit,
  });

  /// One page of the artist grid, in `sort`, with the tab's text filter.
  Future<ArtistPage> artistsPage({
    LibrarySort sort = LibrarySort.nameAsc,
    ArtistFilter filter = const ArtistFilter(),
    required int offset,
    required int limit,
  });

  /// One page of a track list. Album detail uses `TrackScope.album(key)` with the natural sort;
  /// the Tracks tab uses `TrackScope.all()` with its current sort and filter.
  Future<TrackPage> tracksPage({
    required TrackScope scope,
    LibrarySort sort = LibrarySort.nameAsc,
    TrackFilter filter = const TrackFilter(),
    required int offset,
    required int limit,
  });

  /// Scans one album for ReplayGain and writes its tags (same events as the library-wide scan).
  Future<void> scanReplayGainAlbum(String albumKey);
}

/// Transport, queue and key-based scope playback commands.
abstract interface class PlayerBridge {
  /// Plays one album by its opaque key, in stored order, optionally starting at `start`.
  Future<void> playAlbum(String albumKey, {int? start, bool? shuffle});

  /// Plays a key-based scope (artist, playlist, smart playlist, favorites, album, album grid or
  /// explicit album selection). A null `sort` keeps the scope's natural order.
  Future<void> playScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
    int? start,
    bool? shuffle,
  });

  /// Inserts a key-based scope at the front of the "Play next" section.
  Future<void> playNextScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  });

  /// Appends a key-based scope to the end of the "Play next" section.
  Future<void> addScopeToQueue(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  });

  /// Play / pause, previous, next.
  Future<void> togglePlayPause();
  Future<void> next();
  Future<void> previous();

  /// Seeks to an absolute position in seconds, and sets the linear volume (`0.0..=1.0`).
  Future<void> seek(double seconds);
  Future<void> setVolume(double volume);

  /// How often the engine emits position ticks.
  Future<void> setTickMode(TickMode mode);
}

/// The bridge surface the app depends on.
abstract interface class Bridge
    implements EngineBridge, LibraryBridge, PlayerBridge {}
