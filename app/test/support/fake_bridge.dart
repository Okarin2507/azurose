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
    Map<String, List<TrackRow>>? albumTracks,
    this.startsStopped = false,
  }) : albums = albums ?? <AlbumSummary>[],
       albumTracks = albumTracks ?? <String, List<TrackRow>>{};

  /// When true, [events] yields the terminal `engineStopped` item before any snapshot and ends:
  /// the engine shut down before Dart attached.
  bool startsStopped;

  /// The state the next `events()` subscription starts with.
  AppSnapshot currentSnapshot;

  /// The rows `albumsPage` serves; a test may replace the list between reloads.
  List<AlbumSummary> albums;

  /// The rows `tracksPage` serves, keyed by the opaque album key.
  final Map<String, List<TrackRow>> albumTracks;

  /// When set, `albumsPage` waits for it (a controlled reload or a late `loadMore`).
  Completer<void>? albumPageGate;

  /// When set, only a `loadMore` (offset > 0) waits for it.
  Completer<void>? loadMoreGate;

  /// When set, `tracksPage` at offset > 0 waits for it (a late `loadMore` of the track list).
  Completer<void>? trackPageGate;

  /// When true, [shutdown] emits `ShutdownComplete`, as the real engine does.
  bool emitShutdownComplete = false;

  /// The preferences [colorPreferences] returns; a test may change them before
  /// emitting a `settingsChanged` event to exercise live re-theming.
  ColorPreferences preferences = const ColorPreferences(
    accentFromCover: false,
    colorScheme: ColorSchemePreference.system,
  );

  /// The shell settings [shellSettings] returns.
  ShellSettings settings = const ShellSettings(
    showTitlebar: true,
    sidebarVisible: true,
  );

  /// Cover paths by track key, served by [trackCoverPath].
  final Map<String, String?> coverPaths = <String, String?>{};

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
  Future<ColorPreferences> colorPreferences() async {
    calls.add(const BridgeCall('colorPreferences'));
    return preferences;
  }

  @override
  Future<ShellSettings> shellSettings() async {
    calls.add(const BridgeCall('shellSettings'));
    return settings;
  }

  @override
  Future<String?> trackCoverPath(String trackKey) async {
    calls.add(BridgeCall('trackCoverPath', trackKey));
    return coverPaths[trackKey];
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

  @override
  Future<AlbumPage> albumsPage({
    required int offset,
    required int limit,
  }) async {
    calls.add(
      BridgeCall('albumsPage', <String, int>{'offset': offset, 'limit': limit}),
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
  Future<TrackPage> tracksPage({
    required String albumKey,
    required int offset,
    required int limit,
  }) async {
    calls.add(
      BridgeCall('tracksPage', <String, Object>{
        'albumKey': albumKey,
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
    final List<TrackRow> tracks = albumTracks[albumKey] ?? const <TrackRow>[];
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
  Future<void> playAlbum(
    String albumKey, {
    int? start,
    bool shuffle = false,
  }) async {
    calls.add(
      BridgeCall(
        'playAlbum',
        start == null && !shuffle
            ? albumKey
            : <String, Object>{
                'key': albumKey,
                'start': ?start,
                if (shuffle) 'shuffle': true,
              },
      ),
    );
  }

  @override
  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  }) async {
    calls.add(
      BridgeCall('playTracks', <String, Object>{
        'keys': trackKeys,
        'kind': kind.name,
        'title': ?title,
        'key': ?key,
        'start': ?start,
        if (shuffle) 'shuffle': true,
      }),
    );
  }

  @override
  Future<void> insertPlayNext(List<String> trackKeys) async {
    calls.add(BridgeCall('insertPlayNext', trackKeys));
  }

  @override
  Future<void> addToQueue(List<String> trackKeys) async {
    calls.add(BridgeCall('addToQueue', trackKeys));
  }

  @override
  Future<void> insertPlayNextAlbum(String albumKey) async {
    calls.add(BridgeCall('insertPlayNextAlbum', albumKey));
  }

  @override
  Future<void> addAlbumToQueue(String albumKey) async {
    calls.add(BridgeCall('addAlbumToQueue', albumKey));
  }

  @override
  Future<void> jumpToQueue({
    required QueueSection section,
    required int index,
  }) async {
    calls.add(
      BridgeCall('jumpToQueue', <String, Object>{
        'section': section.name,
        'index': index,
      }),
    );
  }

  @override
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
  }) async {
    calls.add(
      BridgeCall('removeFromQueue', <String, Object>{
        'section': section.name,
        'index': index,
      }),
    );
  }

  @override
  Future<void> moveInQueue({
    required QueueSection fromSection,
    required int fromIndex,
    required QueueSection toSection,
    required int toIndex,
  }) async {
    calls.add(
      BridgeCall('moveInQueue', <String, Object>{
        'fromSection': fromSection.name,
        'fromIndex': fromIndex,
        'toSection': toSection.name,
        'toIndex': toIndex,
      }),
    );
  }

  @override
  Future<void> clearQueue(QueueClearScope scope) async {
    calls.add(BridgeCall('clearQueue', scope.name));
  }

  @override
  Future<void> undo(int token) async {
    calls.add(BridgeCall('undo', token));
  }

  @override
  Future<void> deletePlaylist(int id) async {
    calls.add(BridgeCall('deletePlaylist', id));
  }

  @override
  Future<void> deleteSmartPlaylist(int id) async {
    calls.add(BridgeCall('deleteSmartPlaylist', id));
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
  Future<void> toggleShuffle() async {
    calls.add(const BridgeCall('toggleShuffle'));
  }

  @override
  Future<void> cycleRepeat() async {
    calls.add(const BridgeCall('cycleRepeat'));
  }

  @override
  Future<void> toggleMute() async {
    calls.add(const BridgeCall('toggleMute'));
  }

  @override
  Future<void> rescanLibrary() async {
    calls.add(const BridgeCall('rescanLibrary'));
  }

  @override
  Future<void> cancelScan() async {
    calls.add(const BridgeCall('cancelScan'));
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
  PlatformState platform = const PlatformState.empty(),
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
  platform: platform,
);
