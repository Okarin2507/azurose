/// A scriptable [Bridge] for the tests: no FFI, no timers, and every command is recorded.
library;

import 'dart:async';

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
  FakeBridge({required this.currentSnapshot, List<AlbumSummary>? albums})
    : _albums = albums ?? const <AlbumSummary>[];

  /// The state the next `events()` subscription starts with.
  AppSnapshot currentSnapshot;
  final List<AlbumSummary> _albums;
  final StreamController<ProjectionEvent> _events =
      StreamController<ProjectionEvent>.broadcast();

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
    yield ProjectionEvent.snapshot(currentSnapshot);
    yield* _events.stream;
  }

  /// Pushes one event to every subscriber.
  void emit(ProjectionEvent event) => _events.add(event);

  /// Pushes a resync item carrying [snapshot], as the bridge does after a lag.
  void emitResync(AppSnapshot snapshot, {required int skipped}) {
    currentSnapshot = snapshot;
    emit(ProjectionEvent.resync(snapshot, skipped: skipped));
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
    return AlbumPage(
      items: _albums,
      offset: offset,
      total: _albums.length,
      generation: currentSnapshot.libraryMeta.generation,
    );
  }

  @override
  Future<void> playAlbum(String albumKey) async {
    calls.add(BridgeCall('playAlbum', albumKey));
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
  }

  /// Closes the event stream; call it from `addTearDown`.
  Future<void> dispose() => _events.close();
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
