/// The app-side face of the Rust bridge.
///
/// This file is the only bridge surface the app and the projection store
/// consume; the plain immutable models live in `bridge_models.dart`. Neither
/// file knows a generated `src/rust` type (§3.8 Dart rule 1); the frb
/// implementation maps DTOs to these models, and tests implement the same
/// interface with a fake.
library;

import 'package:azurose/core/bridge/bridge_models.dart';

export 'package:azurose/core/bridge/bridge_models.dart';

/// The bridge surface the app depends on.
///
/// Every method is async and must not be called from a widget's `build` (§3.8 Dart rule 2): the
/// `application/` layer calls it and the projection store folds the results.
abstract interface class Bridge {
  /// Starts the engine, or returns the one already running.
  Future<BridgeInfo> init({
    String? appDir,
    bool silentBackend = false,
    List<String> openUris = const [],
  });

  /// The colour preferences and the initial scheme seed, read before the first frame.
  ///
  /// Must not wait for the engine bootstrap (I4): the stored preferences come straight from the
  /// settings file. Changes after startup arrive as events and [colorPreferences].
  Future<ThemeSetup> themeSetup();

  /// The live colour preferences from the engine's settings (accent-from-cover
  /// and the colour-scheme preference), re-read after `Settings::Saved` so the
  /// running app re-themes without a restart (WP5.1).
  Future<ColorPreferences> colorPreferences();

  /// The shell's slice of the settings (`showTitlebar`, `sidebarVisible`).
  Future<ShellSettings> shellSettings();

  /// The cover thumbnail path for one track key, looked up from the track's
  /// album in the bridge (the playback `TrackRef` carries no cover path).
  ///
  /// Null for an unknown key or a cover-less track; the UI shows the letter
  /// tile then. Used by the player cover lookup (`currentCoverProvider`).
  Future<String?> trackCoverPath(String trackKey);

  /// The attach stream: one snapshot item first, then sequenced events already filtered to
  /// `seq > snapshot.seq`; a lagging subscriber gets a resync item carrying a fresh snapshot.
  Stream<ProjectionEvent> events();

  /// One page of the album grid, in the stored (added-descending) order.
  Future<AlbumPage> albumsPage({required int offset, required int limit});

  /// One page of an album's tracks, in the album's own (disc and track) order.
  Future<TrackPage> tracksPage({
    required String albumKey,
    required int offset,
    required int limit,
  });

  /// Plays one album by its opaque key, in stored order, optionally starting at `start`.
  Future<void> playAlbum(String albumKey, {int? start, bool shuffle = false});

  /// Starts a playback source from track keys; the engine resolves the keys.
  ///
  /// [kind], [title] and [key] build the engine's source descriptor. The list
  /// is a track-key list already in the app's hands (a page, a playlist, a
  /// selection): no whole-library list is ever built in Dart.
  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  });

  /// Inserts tracks at the front of "Play next" / appends them to the queue.
  Future<void> insertPlayNext(List<String> trackKeys);
  Future<void> addToQueue(List<String> trackKeys);

  /// The album-level variants build the album's tracks in Rust (GAP-B1).
  Future<void> insertPlayNextAlbum(String albumKey);
  Future<void> addAlbumToQueue(String albumKey);

  /// Jumps to, moves, removes or clears queue rows (O-15, WP5.4).
  Future<void> jumpToQueue({required QueueSection section, required int index});
  Future<void> moveInQueue({
    required QueueSection fromSection,
    required int fromIndex,
    required QueueSection toSection,
    required int toIndex,
  });
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
  });
  Future<void> clearQueue(QueueClearScope scope);

  /// Restores the state before the last undoable edit (the token from
  /// `UndoAvailable`).
  Future<void> undo(int token);

  /// Deletes a custom or smart playlist; the engine announces an undo slot.
  Future<void> deletePlaylist(int id);
  Future<void> deleteSmartPlaylist(int id);

  /// Play / pause, previous, next, shuffle, repeat.
  Future<void> togglePlayPause();
  Future<void> next();
  Future<void> previous();
  Future<void> toggleShuffle();
  Future<void> cycleRepeat();
  Future<void> toggleMute();

  /// Library scan controls (UX_SPEC §7.1 "App").
  Future<void> rescanLibrary();
  Future<void> cancelScan();

  /// Seeks to an absolute position in seconds, and sets the linear volume (`0.0..=1.0`).
  Future<void> seek(double seconds);
  Future<void> setVolume(double volume);

  /// How often the engine emits position ticks.
  Future<void> setTickMode(TickMode mode);

  /// Asks for a clean shutdown; `ShutdownComplete` arrives as the last event.
  Future<void> shutdown();
}
