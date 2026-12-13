/// A scriptable [Bridge] for the tests: no FFI, no timers, and every command is recorded.
library;

import 'dart:async';
import 'dart:math' as math;

import 'package:azurose/core/bridge/bridge.dart';

/// One bridge call, in order, so a test can assert what a widget or notifier sent.
final class BridgeCall {
  const BridgeCall(this.name, [this.argument]);

  final String name;
  final Object? argument;

  @override
  String toString() => 'BridgeCall($name, $argument)';
}

/// A fake bridge: it hands out the current snapshot as each stream's first item and lets the test
/// push events afterwards.
final class FakeBridge implements Bridge {
  FakeBridge({
    required this.currentSnapshot,
    List<AlbumSummary>? albums,
    List<ArtistSummary>? artists,
    List<TrackRow>? libraryTracks,
    Map<String, List<TrackRow>>? albumTracks,
    Map<String, List<TrackRow>>? artistTracks,
    Map<int, List<TrackRow>>? playlistTracks,
    Map<int, List<TrackRow>>? smartPlaylistTracks,
    List<TrackRow>? likedTracks,
    this.startsStopped = false,
  }) : albums = albums ?? <AlbumSummary>[],
       artists = artists ?? <ArtistSummary>[],
       libraryTracks = libraryTracks ?? <TrackRow>[],
       albumTracks = albumTracks ?? <String, List<TrackRow>>{},
       artistTracks = artistTracks ?? <String, List<TrackRow>>{},
       playlistTracks = playlistTracks ?? <int, List<TrackRow>>{},
       smartPlaylistTracks =
           smartPlaylistTracks ?? <int, List<TrackRow>>{},
       likedTracks = likedTracks ?? <TrackRow>[];

  /// When true, [events] yields the terminal `engineStopped` item before any snapshot and ends:
  /// the engine shut down before Dart attached.
  bool startsStopped;

  /// The state the next `events()` subscription starts with.
  AppSnapshot currentSnapshot;

  /// The rows `albumsPage` serves; a test may replace the list between reloads.
  List<AlbumSummary> albums;

  /// The rows `artistsPage` serves; a test may replace the list between reloads.
  List<ArtistSummary> artists;

  /// The rows `tracksPage(TrackScope.all())` serves.
  List<TrackRow> libraryTracks;

  /// The rows `tracksPage` serves, keyed by the opaque album key.
  final Map<String, List<TrackRow>> albumTracks;

  /// The rows `tracksPage(TrackScope.artist(key))` serves.
  final Map<String, List<TrackRow>> artistTracks;

  /// The rows `tracksPage(TrackScope.playlist(id))` serves.
  final Map<int, List<TrackRow>> playlistTracks;

  /// The rows `tracksPage(TrackScope.smartPlaylist(id))` serves.
  final Map<int, List<TrackRow>> smartPlaylistTracks;

  /// The rows `tracksPage(TrackScope.liked())` serves.
  final List<TrackRow> likedTracks;

  /// When set, `albumsPage` waits for it (a controlled reload or a late `loadMore`).
  Completer<void>? albumPageGate;

  /// When set, only a `loadMore` (offset > 0) waits for it.
  Completer<void>? loadMoreGate;

  /// When set, `tracksPage` at offset > 0 waits for it (a late `loadMore` of the track list).
  Completer<void>? trackPageGate;

  /// When true, [shutdown] emits `ShutdownComplete`, as the real engine does.
  bool emitShutdownComplete = false;

  /// Thrown by the next `albumsPage` call once its gate completes (a late failed page).
  Object? albumsPageError;

  /// Thrown by the next `tracksPage` call once its gate completes (a late failed page).
  Object? tracksPageError;

  StreamController<ProjectionEvent>? _events;

  /// Every command call, in order.
  final List<BridgeCall> calls = <BridgeCall>[];

  /// How many times the attach stream was subscribed (a gap re-subscribes).
  int eventsCalls = 0;

  @override
  Future<BridgeInfo> init({
    String? appDir,
    bool silentBackend = false,
    List<String> openUris = const <String>[],
  }) async {
    calls.add(const BridgeCall('init'));
    return const BridgeInfo(
      appDir: '/tmp/azurose-test',
      backend: BridgeBackend.silent,
      reused: false,
    );
  }

  @override
  Future<ThemeSetup> themeSetup() async {
    calls.add(const BridgeCall('themeSetup'));
    return const ThemeSetup(
      seed: 0x6750A4,
      accentFromCover: false,
      colorScheme: ColorSchemePreference.system,
    );
  }

  @override
  Stream<ProjectionEvent> events() async* {
    eventsCalls++;
    final StreamController<ProjectionEvent> controller =
        StreamController<ProjectionEvent>.broadcast();
    _events = controller;
    if (startsStopped) {
      yield const ProjectionEvent(
        kind: ProjectionEventKind.engineStopped,
        seq: 0,
        engineStopped: true,
      );
      return;
    }
    yield ProjectionEvent.snapshot(currentSnapshot);
    yield* controller.stream;
  }

  /// Pushes one event to every subscriber of the latest attach stream.
  void emit(ProjectionEvent event) => _events?.add(event);

  /// Pushes a resync item carrying [snapshot], as the bridge does after a lag.
  void emitResync(AppSnapshot snapshot, {required int skipped}) {
    currentSnapshot = snapshot;
    emit(ProjectionEvent.resync(snapshot, skipped: skipped));
  }

  /// Ends the current attach stream without a snapshot, as a crashed engine would.
  Future<void> endEvents() async {
    final StreamController<ProjectionEvent>? controller = _events;
    _events = null;
    await controller?.close();
  }

  /// Replaces the state the next subscription (or resync) starts from.
  void setSnapshot(AppSnapshot snapshot) => currentSnapshot = snapshot;

  List<TrackRow> tracksForScope(TrackScope scope) => switch (scope.kind) {
    TrackScopeKind.all => libraryTracks,
    TrackScopeKind.album => albumTracks[scope.key] ?? const <TrackRow>[],
    TrackScopeKind.artist => artistTracks[scope.key] ?? const <TrackRow>[],
    TrackScopeKind.playlist =>
      playlistTracks[scope.id] ?? const <TrackRow>[],
    TrackScopeKind.liked => likedTracks,
    TrackScopeKind.smartPlaylist =>
      smartPlaylistTracks[scope.id] ?? const <TrackRow>[],
  };

  @override
  Future<AlbumPage> albumsPage({
    LibrarySort sort = LibrarySort.addedDesc,
    AlbumFilter filter = const AlbumFilter(),
    required int offset,
    required int limit,
  }) async {
    calls.add(
      BridgeCall('albumsPage', <String, Object>{
        'sort': sort,
        'filter': filter,
        'offset': offset,
        'limit': limit,
      }),
    );
    if (offset == 0) {
      await albumPageGate?.future;
    } else {
      await loadMoreGate?.future;
    }
    final Object? error = albumsPageError;
    if (error != null) {
      throw error;
    }
    final int start = math.min(offset, albums.length);
    final int end = math.min(offset + limit, albums.length);
    return AlbumPage(
      items: albums.sublist(start, end),
      offset: offset,
      total: albums.length,
      generation: currentSnapshot.libraryMeta.generation,
    );
  }

  @override
  Future<ArtistPage> artistsPage({
    LibrarySort sort = LibrarySort.nameAsc,
    ArtistFilter filter = const ArtistFilter(),
    required int offset,
    required int limit,
  }) async {
    calls.add(
      BridgeCall('artistsPage', <String, Object>{
        'sort': sort,
        'filter': filter,
        'offset': offset,
        'limit': limit,
      }),
    );
    final int start = math.min(offset, artists.length);
    final int end = math.min(offset + limit, artists.length);
    return ArtistPage(
      items: artists.sublist(start, end),
      offset: offset,
      total: artists.length,
      generation: currentSnapshot.libraryMeta.generation,
    );
  }

  @override
  Future<TrackPage> tracksPage({
    required TrackScope scope,
    LibrarySort sort = LibrarySort.nameAsc,
    TrackFilter filter = const TrackFilter(),
    required int offset,
    required int limit,
  }) async {
    calls.add(
      BridgeCall('tracksPage', <String, Object>{
        'scope': scope,
        'sort': sort,
        'filter': filter,
        'offset': offset,
        'limit': limit,
      }),
    );
    if (offset > 0) {
      await trackPageGate?.future;
    }
    final Object? error = tracksPageError;
    if (error != null) {
      throw error;
    }
    final List<TrackRow> tracks = tracksForScope(scope);
    final int start = math.min(offset, tracks.length);
    final int end = math.min(offset + limit, tracks.length);
    return TrackPage(
      items: tracks.sublist(start, end),
      offset: offset,
      total: tracks.length,
      generation: currentSnapshot.libraryMeta.generation,
    );
  }

  @override
  Future<void> playAlbum(String albumKey, {int? start, bool? shuffle}) async {
    calls.add(
      BridgeCall(
        'playAlbum',
        start == null && shuffle == null
            ? albumKey
            : shuffle == null
            ? <String, Object>{'key': albumKey, 'start': start!}
            : <String, Object?>{
                'key': albumKey,
                'start': start,
                'shuffle': shuffle,
              },
      ),
    );
  }

  @override
  Future<void> playScope(
    TrackScope scope, {
    LibrarySort sort = LibrarySort.nameAsc,
    TrackFilter filter = const TrackFilter(),
    int? start,
    bool? shuffle,
  }) async {
    calls.add(
      BridgeCall('playScope', <String, Object?>{
        'scope': scope,
        'sort': sort,
        'filter': filter,
        'start': start,
        'shuffle': shuffle,
      }),
    );
  }

  @override
  Future<void> playNextScope(
    TrackScope scope, {
    LibrarySort sort = LibrarySort.nameAsc,
    TrackFilter filter = const TrackFilter(),
  }) async {
    calls.add(
      BridgeCall('playNextScope', <String, Object>{
        'scope': scope,
        'sort': sort,
        'filter': filter,
      }),
    );
  }

  @override
  Future<void> addScopeToQueue(
    TrackScope scope, {
    LibrarySort sort = LibrarySort.nameAsc,
    TrackFilter filter = const TrackFilter(),
  }) async {
    calls.add(
      BridgeCall('addScopeToQueue', <String, Object>{
        'scope': scope,
        'sort': sort,
        'filter': filter,
      }),
    );
  }

  @override
  Future<void> scanReplayGainAlbum(String albumKey) async {
    calls.add(BridgeCall('scanReplayGainAlbum', albumKey));
  }

  @override
  Future<void> togglePlayPause() async {
    calls.add(const BridgeCall('togglePlayPause'));
  }

  @override
  Future<void> next() async {
    calls.add(const BridgeCall('next'));
  }

  @override
  Future<void> previous() async {
    calls.add(const BridgeCall('previous'));
  }

  @override
  Future<void> seek(double seconds) async {
    calls.add(BridgeCall('seek', seconds));
  }

  @override
  Future<void> setVolume(double volume) async {
    calls.add(BridgeCall('setVolume', volume));
  }

  @override
  Future<void> setTickMode(TickMode mode) async {
    calls.add(BridgeCall('setTickMode', mode));
  }

  @override
  Future<void> shutdown() async {
    calls.add(const BridgeCall('shutdown'));
    if (emitShutdownComplete) {
      emit(ProjectionEvent(seq: currentSnapshot.seq + 1, engineStopped: true));
    }
  }

  /// Closes the event stream; call it from `addTearDown`.
  Future<void> dispose() => endEvents();
}

/// A snapshot with neutral values; override what a test cares about.
AppSnapshot testSnapshot({
  int seq = 1,
  Track? current,
  bool playing = false,
  double positionS = 0,
  double durationS = 0,
  int libraryGeneration = 1,
  int albumCount = 0,
  QueueState? queue,
  AudioState? audio,
}) => AppSnapshot(
  seq: seq,
  playback: PlaybackState(
    current: current,
    playing: playing,
    positionS: positionS,
    durationS: durationS,
    buffering: false,
  ),
  queue:
      queue ??
      const QueueState(
        revision: 0,
        playNextLen: 0,
        sourceLen: 0,
        playNextPos: 0,
        shuffle: false,
        repeat: RepeatMode.off,
        canNext: false,
        canPrevious: false,
      ),
  audio:
      audio ??
      const AudioState(
        volume: 1,
        muted: false,
        isDirect: false,
        bitPerfectKind: BitPerfect.inactive,
      ),
  libraryMeta: LibraryMeta(
    generation: libraryGeneration,
    albumCount: albumCount,
    trackCount: 0,
    restoredFromBackup: false,
  ),
  settingsGeneration: 0,
  collectionsGeneration: 0,
  statsGeneration: 0,
);
