/// A scriptable [Bridge] for the tests: no FFI, no timers, and every command is recorded.
library;

import 'dart:async';
import 'dart:convert';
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

/// The info [FakeBridge.init] returns; the pump harnesses also install it as
/// the `bridgeInfoProvider` override, like bootstrap does for the real one.
const BridgeInfo testBridgeInfo = BridgeInfo(
  appDir: '/tmp/azurose-test',
  backend: BridgeBackend.silent,
  reused: false,
);

/// Why the fake refused a playback command.
enum FakeBridgeErrorCode { nothingToPlay, invalidArgument }

/// The fake's stand-in for the bridge's stable error codes.
final class FakeBridgeError extends Error {
  FakeBridgeError(this.code, this.message);

  final FakeBridgeErrorCode code;
  final String message;

  @override
  String toString() => 'FakeBridgeError($code): $message';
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
    Set<String>? likedTrackKeys,
    List<PlaylistHit>? searchPlaylists,
    this.startsStopped = false,
  }) : albums = albums ?? <AlbumSummary>[],
       artists = artists ?? <ArtistSummary>[],
       libraryTracks = libraryTracks ?? <TrackRow>[],
       albumTracks = albumTracks ?? <String, List<TrackRow>>{},
       artistTracks = artistTracks ?? <String, List<TrackRow>>{},
       playlistTracks = playlistTracks ?? <int, List<TrackRow>>{},
       smartPlaylistTracks = smartPlaylistTracks ?? <int, List<TrackRow>>{},
       likedTracks = likedTracks ?? <TrackRow>[],
       likedTrackKeys = likedTrackKeys ?? <String>{},
       searchPlaylists = searchPlaylists ?? <PlaylistHit>[];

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

  /// The favorite track keys the fake's Favorites chip and track filter check.
  final Set<String> likedTrackKeys;

  /// The "Play next" queue rows `queuePage` serves; queue edits mutate this
  /// list the way the engine mutates its queue (WP5.4 tests).
  List<Track> playNextQueueTracks = <Track>[];

  /// The source-section queue rows `queuePage` serves (WP5.4 tests).
  List<Track> sourceQueueTracks = <Track>[];

  /// Every playlist `createPlaylistWithTracks` was asked to create, in order.
  final List<({String name, List<String> trackIds})> createdPlaylists =
      <({String name, List<String> trackIds})>[];

  /// The playlists `search` matches against (name only, like the engine).
  List<PlaylistHit> searchPlaylists;

  /// When set, `search` waits for it (a stale-query / loading test).
  Completer<void>? searchGate;

  /// When set, `search` throws it after its gate completes.
  Object? searchError;

  /// The candidates `searchOnlineLyrics` serves (WP5.16c picker tests).
  List<OnlineLyricCandidate> onlineLyricsCandidates =
      const <OnlineLyricCandidate>[];

  /// The candidates `searchOnlineAlbumCovers` serves.
  List<OnlineCoverCandidate> onlineCoverCandidates =
      const <OnlineCoverCandidate>[];

  /// The picture `artistPicture` returns; null means the artist has none.
  ArtistPicture? artistPictureResult;

  /// The lyrics doc `reloadLyrics` answers with (WP5.4): null means the
  /// current track has no lyrics, exactly like the engine's loaded-none.
  /// Tests set this before pumping the Lyrics tab.
  LyricsDoc? currentLyricsDoc;

  /// Whether `reloadLyrics` auto-emits `Lyrics::Updated` like the engine
  /// (default). A loading-state test turns it off.
  bool autoEmitLyricsOnReload = true;

  /// When true, `reloadLyrics` throws (WP5.4 review: load-failure state).
  bool reloadLyricsFails = false;

  /// When set, `searchOnlineLyrics` waits for this completer (a slow
  /// provider search; the stale-track race test completes it late).
  Completer<List<OnlineLyricCandidate>>? lyricsSearchGate;

  /// When set, `queuePage` throws it (the save-read failure test).
  Object? queuePageError;

  /// Sequence counter for bridge-originated events; manual `emit` calls in
  /// tests advance it too, so seq stays consecutive either way.
  late int _autoSeq = currentSnapshot.seq;

  /// The preview `previewPlaylistLinkImport` returns when no [linkImportError] is set.
  RemotePlaylistPreview? linkImportPreview;

  /// When set, `previewPlaylistLinkImport` throws it (an invalid/private link).
  Object? linkImportError;

  /// The summary `inspectBackupZip` returns when no [backupZipError] is set (GAP-B5).
  ZipArchiveSummary? backupZipSummary;

  /// When set, `inspectBackupZip` throws it (a missing/invalid ZIP).
  Object? backupZipError;

  /// The UI-state store (GAP-U1): `ui.` keys to JSON texts, as the engine would hold them.
  final Map<String, String> uiStateStore = <String, String>{};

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
    return testBridgeInfo;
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

  /// When true, [events] never emits (the projection stays `loading`).
  bool hangEvents = false;

  /// When set, [uiState] waits for it (the onboarding skip flag still
  /// loading, WP5.13 review gate-safety tests).
  Completer<Map<String, String>>? uiStateGate;

  @override
  Stream<ProjectionEvent> events() async* {
    eventsCalls++;
    if (hangEvents) {
      await Completer<void>().future;
      return;
    }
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
  void emit(ProjectionEvent event) {
    if (event.seq > _autoSeq) {
      _autoSeq = event.seq;
    }
    _events?.add(event);
  }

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

  /// Applies text/chips/sort the way the engine does, on the fixture data.
  List<TrackRow> tracksForScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  }) => switch (scope.kind) {
    TrackScopeKind.all =>
      sort == null
          ? libraryTracks
                .where((TrackRow track) => _trackMatches(track, filter))
                .toList(growable: false)
          : _sortedTracks(
              libraryTracks.where(
                (TrackRow track) => _trackMatches(track, filter),
              ),
              sort,
            ),
    TrackScopeKind.album =>
      sort == null
          ? (albumTracks[scope.key] ?? const <TrackRow>[])
                .where((TrackRow track) => _trackMatches(track, filter))
                .toList(growable: false)
          : _sortedTracks(
              (albumTracks[scope.key] ?? const <TrackRow>[]).where(
                (TrackRow track) => _trackMatches(track, filter),
              ),
              sort,
            ),
    TrackScopeKind.artist =>
      sort == null
          ? (artistTracks[scope.key] ?? const <TrackRow>[])
                .where((TrackRow track) => _trackMatches(track, filter))
                .toList(growable: false)
          : _sortedTracks(
              (artistTracks[scope.key] ?? const <TrackRow>[]).where(
                (TrackRow track) => _trackMatches(track, filter),
              ),
              sort,
            ),
    // Collection scopes keep their stored order; the library filter does not apply.
    TrackScopeKind.playlist => playlistTracks[scope.id] ?? const <TrackRow>[],
    TrackScopeKind.liked => likedTracks,
    TrackScopeKind.smartPlaylist =>
      smartPlaylistTracks[scope.id] ?? const <TrackRow>[],
    TrackScopeKind.albums => _albumScopeTracks(scope),
    TrackScopeKind.albumKeys =>
      (scope.keys ?? const <String>[])
          .expand((String key) => albumTracks[key] ?? const <TrackRow>[])
          .toList(growable: false),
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
    final List<AlbumSummary> rows = _sortedAlbums(
      albums.where((AlbumSummary album) => _albumMatches(album, filter)),
      sort,
    );
    final int start = math.min(offset, rows.length);
    final int end = math.min(offset + limit, rows.length);
    return AlbumPage(
      items: rows.sublist(start, end),
      offset: offset,
      total: rows.length,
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
    final List<ArtistSummary> rows = _sortedArtists(
      artists.where((ArtistSummary artist) => _artistMatches(artist, filter)),
      sort,
    );
    final int start = math.min(offset, rows.length);
    final int end = math.min(offset + limit, rows.length);
    return ArtistPage(
      items: rows.sublist(start, end),
      offset: offset,
      total: rows.length,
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
    final List<TrackRow> tracks = tracksForScope(
      scope,
      sort: sort,
      filter: filter,
    );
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
  Future<SearchResults> search(String query) async {
    calls.add(BridgeCall('search', query));
    await searchGate?.future;
    final Object? error = searchError;
    if (error != null) {
      throw error;
    }
    if (query.trim().isEmpty) {
      return const SearchResults(
        tracks: <TrackRow>[],
        albums: <AlbumSummary>[],
        artists: <ArtistSummary>[],
        playlists: <PlaylistHit>[],
      );
    }
    final List<TrackRow> allTracks = libraryTracks.isNotEmpty
        ? libraryTracks
        : <TrackRow>{
            for (final List<TrackRow> rows in albumTracks.values) ...rows,
          }.toList(growable: false);
    final List<TrackRow> tracks = allTracks
        .where(
          (TrackRow track) => _matchesText(query, <String>[
            track.title,
            track.artist,
            track.album,
          ]),
        )
        .toList(growable: false);
    final List<AlbumSummary> matchedAlbums = albums
        .where(
          (AlbumSummary album) =>
              _matchesText(query, <String>[album.name, album.artist]),
        )
        .toList(growable: false);
    final List<ArtistSummary> matchedArtists = artists
        .where(
          (ArtistSummary artist) => _matchesText(query, <String>[artist.name]),
        )
        .toList(growable: false);
    final List<PlaylistHit> matchedPlaylists = searchPlaylists
        .where(
          (PlaylistHit playlist) =>
              _matchesText(query, <String>[playlist.name]),
        )
        .toList(growable: false);
    return SearchResults(
      tracks: tracks.take(200).toList(growable: false),
      albums: matchedAlbums.take(60).toList(growable: false),
      artists: matchedArtists.take(60).toList(growable: false),
      playlists: matchedPlaylists,
      truncated: SearchTruncation(
        tracks: tracks.length > 200,
        albums: matchedAlbums.length > 60,
        artists: matchedArtists.length > 60,
      ),
    );
  }

  @override
  Future<void> playAlbum(String albumKey, {int? start, bool? shuffle}) async {
    calls.add(
      BridgeCall(
        'playAlbum',
        start == null && (shuffle == null || !shuffle)
            ? albumKey
            : shuffle == null
            ? <String, Object>{'key': albumKey, 'start': start!}
            : <String, Object?>{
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

  List<Track> _queueList(QueueSection section) => switch (section) {
    QueueSection.playNext => playNextQueueTracks,
    QueueSection.source => sourceQueueTracks,
  };

  @override
  Future<QueuePage> queuePage({
    required QueueSection section,
    required int offset,
    required int limit,
  }) async {
    calls.add(
      BridgeCall('queuePage', <String, Object>{
        'section': section.name,
        'offset': offset,
        'limit': limit,
      }),
    );
    final Object? error = queuePageError;
    if (error != null) {
      throw error;
    }
    final List<Track> rows = _queueList(section);
    final int start = math.min(offset, rows.length);
    final int end = math.min(offset + limit, rows.length);
    return QueuePage(
      items: <QueueItem>[
        for (int index = start; index < end; index++)
          QueueItem(
            ref: QueueRef(section: section, index: index),
            track: rows[index],
          ),
      ],
      offset: offset,
      total: rows.length,
      generation: currentSnapshot.queue.revision,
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
    final List<Track> rows = _queueList(section);
    if (index >= 0 && index < rows.length) {
      rows.removeAt(index);
    }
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
    final List<Track> from = _queueList(fromSection);
    if (fromIndex < 0 || fromIndex >= from.length) {
      return;
    }
    final Track moved = from.removeAt(fromIndex);
    final List<Track> to = _queueList(toSection);
    final int target = math.max(0, math.min(toIndex, to.length));
    to.insert(target, moved);
  }

  @override
  Future<void> clearQueue(QueueClearScope scope) async {
    calls.add(BridgeCall('clearQueue', scope.name));
    final QueueState queue = currentSnapshot.queue;
    switch (scope) {
      case QueueClearScope.all:
        playNextQueueTracks.clear();
        sourceQueueTracks.clear();
      case QueueClearScope.playNext:
        playNextQueueTracks.clear();
      case QueueClearScope.source:
        sourceQueueTracks.clear();
      case QueueClearScope.upcoming:
        if (queue.playNextPos < playNextQueueTracks.length) {
          playNextQueueTracks.removeRange(
            math.max(0, queue.playNextPos),
            playNextQueueTracks.length,
          );
        }
        final int sourceStart = queue.upcomingSourceStart;
        if (sourceStart < sourceQueueTracks.length) {
          sourceQueueTracks.removeRange(
            math.max(0, sourceStart),
            sourceQueueTracks.length,
          );
        }
    }
  }

  @override
  Future<void> createPlaylistWithTracks({
    required String name,
    required List<String> trackIds,
  }) async {
    calls.add(
      BridgeCall('createPlaylistWithTracks', <String, Object>{
        'name': name,
        'trackIds': trackIds,
      }),
    );
    createdPlaylists.add((name: name, trackIds: List<String>.of(trackIds)));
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
  Future<void> playScope(
    TrackScope scope, {
    LibrarySort? sort,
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
    final List<TrackRow> tracks = tracksForScope(
      scope,
      sort: sort,
      filter: filter,
    );
    if (tracks.isEmpty) {
      throw FakeBridgeError(
        FakeBridgeErrorCode.nothingToPlay,
        'none of the requested tracks are in the library',
      );
    }
    if (start != null && (start < 0 || start >= tracks.length)) {
      throw FakeBridgeError(
        FakeBridgeErrorCode.invalidArgument,
        'the start index is past the end of the scope',
      );
    }
  }

  @override
  Future<void> playNextScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  }) async {
    calls.add(
      BridgeCall('playNextScope', <String, Object?>{
        'scope': scope,
        'sort': sort,
        'filter': filter,
      }),
    );
    if (tracksForScope(scope, sort: sort, filter: filter).isEmpty) {
      throw FakeBridgeError(
        FakeBridgeErrorCode.nothingToPlay,
        'none of the requested tracks are in the library',
      );
    }
  }

  @override
  Future<void> addScopeToQueue(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  }) async {
    calls.add(
      BridgeCall('addScopeToQueue', <String, Object?>{
        'scope': scope,
        'sort': sort,
        'filter': filter,
      }),
    );
    if (tracksForScope(scope, sort: sort, filter: filter).isEmpty) {
      throw FakeBridgeError(
        FakeBridgeErrorCode.nothingToPlay,
        'none of the requested tracks are in the library',
      );
    }
  }

  @override
  Future<void> scanReplayGainAlbum(String albumKey) async {
    calls.add(BridgeCall('scanReplayGainAlbum', albumKey));
  }

  @override
  Future<List<OnlineLyricCandidate>> searchOnlineLyrics({
    required String title,
    String artist = '',
    String album = '',
    double? durationS,
  }) async {
    calls.add(BridgeCall('searchOnlineLyrics', title));
    final Completer<List<OnlineLyricCandidate>>? gate = lyricsSearchGate;
    if (gate != null) {
      return gate.future;
    }
    return onlineLyricsCandidates;
  }

  @override
  Future<void> applyLyrics({
    required String trackId,
    required String text,
    required LyricsSaveTarget target,
  }) async {
    calls.add(BridgeCall('applyLyrics', trackId));
  }

  @override
  Future<void> reloadLyrics() async {
    calls.add(const BridgeCall('reloadLyrics'));
    if (reloadLyricsFails) {
      throw FakeBridgeError(
        FakeBridgeErrorCode.invalidArgument,
        'the lyrics file could not be read',
      );
    }
    if (autoEmitLyricsOnReload) {
      emit(
        ProjectionEvent(
          seq: ++_autoSeq,
          lyricsChanged: true,
          lyrics: LyricsUpdated(
            trackId: currentSnapshot.playback.current?.key,
            doc: currentLyricsDoc,
          ),
        ),
      );
    }
  }

  @override
  Future<List<OnlineCoverCandidate>> searchOnlineAlbumCovers({
    required String artist,
    required String album,
  }) async {
    calls.add(BridgeCall('searchOnlineAlbumCovers', album));
    return onlineCoverCandidates;
  }

  @override
  Future<void> setAlbumCoverFromUrls({
    required String albumKey,
    required List<String> urls,
  }) async {
    calls.add(BridgeCall('setAlbumCoverFromUrls', albumKey));
  }

  @override
  Future<ArtistPicture?> artistPicture(String artistKey) async {
    calls.add(BridgeCall('artistPicture', artistKey));
    return artistPictureResult;
  }

  @override
  Future<void> changeArtistPicture({
    required String artistKey,
    required String imagePath,
  }) async {
    calls.add(BridgeCall('changeArtistPicture', imagePath));
  }

  @override
  Future<void> resetArtistPicture(String artistKey) async {
    calls.add(BridgeCall('resetArtistPicture', artistKey));
  }

  @override
  Future<void> refreshArtistPicture({
    required String artistKey,
    String artistName = '',
  }) async {
    calls.add(BridgeCall('refreshArtistPicture', artistKey));
  }

  @override
  Future<void> refreshAllArtistPictures() async {
    calls.add(const BridgeCall('refreshAllArtistPictures'));
  }

  @override
  Future<RemotePlaylistPreview> previewPlaylistLinkImport(String url) async {
    calls.add(BridgeCall('previewPlaylistLinkImport', url));
    final Object? error = linkImportError;
    if (error != null) {
      throw error;
    }
    return linkImportPreview ??
        const RemotePlaylistPreview(
          source: LinkImportSource.spotify,
          name: '',
          matched: <MatchedRemoteTrack>[],
          unmatched: <UnmatchedRemoteTrack>[],
        );
  }

  @override
  Future<void> createPlaylistFromLinkImport({
    required String name,
    required List<String> trackIds,
  }) async {
    calls.add(BridgeCall('createPlaylistFromLinkImport', name));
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

  /// The folders [pickMusicFolders] returns; empty simulates cancelling the
  /// portal dialog, exactly like the real picker.
  List<String> pickedFolders = const <String>[];

  /// When set, [pickMusicFolders] throws it (the onboarding failure state).
  Object? pickFoldersError;

  /// When set, [pickMusicFolders] waits for it (the picker is "open"), so a
  /// test can act while a pick is in flight.
  Completer<List<String>>? pickGate;

  @override
  Future<List<String>> pickMusicFolders() async {
    calls.add(const BridgeCall('pickMusicFolders'));
    final Completer<List<String>>? gate = pickGate;
    if (gate != null) {
      return gate.future;
    }
    final Object? error = pickFoldersError;
    if (error != null) {
      throw error;
    }
    return pickedFolders;
  }

  @override
  Future<void> scanFolders(List<String> folders) async {
    calls.add(BridgeCall('scanFolders', folders));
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

  @override
  Future<Map<String, String>> uiState() async {
    calls.add(const BridgeCall('uiState'));
    final Completer<Map<String, String>>? gate = uiStateGate;
    if (gate != null) {
      return gate.future;
    }
    final List<String> keys = uiStateStore.keys.toList()..sort();
    return <String, String>{
      for (final String key in keys) key: uiStateStore[key]!,
    };
  }

  @override
  Future<void> setUiState(Map<String, String?> patch) async {
    calls.add(BridgeCall('setUiState', patch));
    // The real bridge rejects the whole patch before sending; the fake mirrors that.
    for (final MapEntry<String, String?> entry in patch.entries) {
      if (!entry.key.startsWith('ui.') || entry.key.length <= 3) {
        throw FakeBridgeError(
          FakeBridgeErrorCode.invalidArgument,
          'UI state key ${entry.key} must start with "ui."',
        );
      }
      final String? json = entry.value;
      if (json != null) {
        try {
          jsonDecode(json);
        } on FormatException {
          throw FakeBridgeError(
            FakeBridgeErrorCode.invalidArgument,
            'UI state value for ${entry.key} is not valid JSON',
          );
        }
      }
    }
    for (final MapEntry<String, String?> entry in patch.entries) {
      if (entry.value == null) {
        uiStateStore.remove(entry.key);
      } else {
        uiStateStore[entry.key] = entry.value!;
      }
    }
  }

  @override
  Future<ZipArchiveSummary> inspectBackupZip(String path) async {
    calls.add(BridgeCall('inspectBackupZip', path));
    final Object? error = backupZipError;
    if (error != null) {
      throw error;
    }
    final ZipArchiveSummary? summary = backupZipSummary;
    if (summary != null) {
      return summary;
    }
    throw FakeBridgeError(
      FakeBridgeErrorCode.invalidArgument,
      'no backup at $path',
    );
  }

  bool _recent(int addedAt) {
    if (addedAt <= 0) {
      return false;
    }
    const int windowMs = 30 * 24 * 60 * 60 * 1000;
    return DateTime.now().millisecondsSinceEpoch - addedAt <= windowMs;
  }

  bool _isDsd(TrackRow track) => track.codec.toUpperCase().startsWith('DSD');

  bool _isLossless(TrackRow track) {
    const Set<String> codecs = <String>{
      'FLAC',
      'ALAC',
      'WAV',
      'PCM',
      'AIFF',
      'WV',
      'WAVPACK',
      'APE',
      'MONKEY',
    };
    return !_isDsd(track) && codecs.contains(track.codec.toUpperCase());
  }

  bool _isHiRes(TrackRow track) =>
      _isLossless(track) &&
      (track.bitsPerSample > 16 || track.sampleRate > 48_000);

  bool _matchesText(String? text, Iterable<String> fields) {
    final List<String> terms = (text ?? '')
        .toLowerCase()
        .split(RegExp(r'\s+'))
        .where((String term) => term.isNotEmpty)
        .toList(growable: false);
    if (terms.isEmpty) {
      return true;
    }
    final List<String> folded = fields
        .map((String field) => field.toLowerCase())
        .toList(growable: false);
    return terms.every(
      (String term) => folded.any((String field) => field.contains(term)),
    );
  }

  bool _trackMatches(TrackRow track, TrackFilter filter) {
    if (!_matchesText(filter.text, <String>[
      track.title,
      track.artist,
      track.album,
    ])) {
      return false;
    }
    if (filter.favorites && !likedTrackKeys.contains(track.key)) {
      return false;
    }
    if (filter.hiRes && !_isHiRes(track)) {
      return false;
    }
    if (filter.lossless && !_isLossless(track)) {
      return false;
    }
    if (filter.dsd && !_isDsd(track)) {
      return false;
    }
    if (filter.recentlyAdded && !_recent(track.addedAt)) {
      return false;
    }
    return true;
  }

  bool _albumMatches(AlbumSummary album, AlbumFilter filter) {
    if (filter.artistKey != null &&
        album.artist.toLowerCase() != filter.artistKey) {
      return false;
    }
    if (!_matchesText(filter.text, <String>[album.name, album.artist])) {
      return false;
    }
    final List<TrackRow> tracks = albumTracks[album.key] ?? const <TrackRow>[];
    if (filter.favorites &&
        !tracks.any((TrackRow track) => likedTrackKeys.contains(track.key))) {
      return false;
    }
    if (filter.hiRes && !tracks.any(_isHiRes)) {
      return false;
    }
    if (filter.lossless && !tracks.any(_isLossless)) {
      return false;
    }
    if (filter.dsd && !tracks.any(_isDsd)) {
      return false;
    }
    if (filter.recentlyAdded && !_recent(album.addedAt)) {
      return false;
    }
    return true;
  }

  bool _artistMatches(ArtistSummary artist, ArtistFilter filter) =>
      _matchesText(filter.text, <String>[artist.name]);

  List<AlbumSummary> _sortedAlbums(
    Iterable<AlbumSummary> rows,
    LibrarySort sort,
  ) {
    int byName(AlbumSummary a, AlbumSummary b) =>
        a.name.toLowerCase().compareTo(b.name.toLowerCase());
    return _stableSort(
      rows,
      (AlbumSummary a, AlbumSummary b) => switch (sort) {
        LibrarySort.addedDesc => b.addedAt.compareTo(a.addedAt),
        LibrarySort.addedAsc => a.addedAt.compareTo(b.addedAt),
        LibrarySort.nameAsc => byName(a, b),
        LibrarySort.nameDesc => byName(b, a),
        LibrarySort.artistAsc => a.artist.toLowerCase().compareTo(
          b.artist.toLowerCase(),
        ),
        LibrarySort.artistDesc => b.artist.toLowerCase().compareTo(
          a.artist.toLowerCase(),
        ),
        LibrarySort.yearDesc => b.year.compareTo(a.year),
        LibrarySort.yearAsc => a.year.compareTo(b.year),
        LibrarySort.playedDesc ||
        LibrarySort.playsDesc => b.addedAt.compareTo(a.addedAt),
        LibrarySort.playedAsc ||
        LibrarySort.playsAsc => a.addedAt.compareTo(b.addedAt),
      },
    );
  }

  List<ArtistSummary> _sortedArtists(
    Iterable<ArtistSummary> rows,
    LibrarySort sort,
  ) {
    int byName(ArtistSummary a, ArtistSummary b) =>
        a.name.toLowerCase().compareTo(b.name.toLowerCase());
    return _stableSort(
      rows,
      (ArtistSummary a, ArtistSummary b) => switch (sort) {
        LibrarySort.addedDesc => b.newestAddedAt.compareTo(a.newestAddedAt),
        LibrarySort.addedAsc => a.newestAddedAt.compareTo(b.newestAddedAt),
        LibrarySort.nameDesc || LibrarySort.artistDesc => byName(b, a),
        LibrarySort.playedDesc ||
        LibrarySort.playsDesc => b.newestAddedAt.compareTo(a.newestAddedAt),
        LibrarySort.playedAsc ||
        LibrarySort.playsAsc => a.newestAddedAt.compareTo(b.newestAddedAt),
        LibrarySort.nameAsc ||
        LibrarySort.artistAsc ||
        LibrarySort.yearAsc ||
        LibrarySort.yearDesc => byName(a, b),
      },
    );
  }

  List<TrackRow> _sortedTracks(Iterable<TrackRow> rows, LibrarySort sort) {
    int byTitle(TrackRow a, TrackRow b) =>
        a.title.toLowerCase().compareTo(b.title.toLowerCase());
    int byArtist(TrackRow a, TrackRow b) =>
        a.artist.toLowerCase().compareTo(b.artist.toLowerCase());
    return _stableSort(
      rows,
      (TrackRow a, TrackRow b) => switch (sort) {
        LibrarySort.nameAsc => byTitle(a, b),
        LibrarySort.nameDesc => byTitle(b, a),
        LibrarySort.artistAsc => byArtist(a, b),
        LibrarySort.artistDesc => byArtist(b, a),
        LibrarySort.yearDesc => b.year.compareTo(a.year),
        LibrarySort.yearAsc => a.year.compareTo(b.year),
        LibrarySort.addedDesc => b.addedAt.compareTo(a.addedAt),
        LibrarySort.addedAsc => a.addedAt.compareTo(b.addedAt),
        LibrarySort.playedDesc ||
        LibrarySort.playsDesc => b.addedAt.compareTo(a.addedAt),
        LibrarySort.playedAsc ||
        LibrarySort.playsAsc => a.addedAt.compareTo(b.addedAt),
      },
    );
  }

  /// Dart's `List.sort` is not stable; the engine's sorts are. Keep equal keys in fixture order.
  List<T> _stableSort<T>(Iterable<T> rows, int Function(T, T) compare) {
    final List<(int, T)> indexed = rows.indexed.toList(growable: false);
    indexed.sort(((int, T) a, (int, T) b) {
      final int order = compare(a.$2, b.$2);
      return order != 0 ? order : a.$1.compareTo(b.$1);
    });
    return indexed.map(((int, T) row) => row.$2).toList(growable: false);
  }

  List<TrackRow> _albumScopeTracks(TrackScope scope) {
    final AlbumFilter filter = scope.filter ?? const AlbumFilter();
    final List<AlbumSummary> rows = _sortedAlbums(
      albums.where((AlbumSummary album) => _albumMatches(album, filter)),
      scope.sort ?? LibrarySort.addedDesc,
    );
    return rows
        .expand(
          (AlbumSummary album) => albumTracks[album.key] ?? const <TrackRow>[],
        )
        .toList(growable: false);
  }

  /// Closes the event stream; call it from `addTearDown`.
  Future<void> dispose() => endEvents();
}

/// A snapshot with neutral values; override what a test cares about.
///
/// [libraryFolderCount] defaults to 1 (an upgraded install with folders), so
/// the onboarding gate stays out of tests that are not about first run; the
/// WP5.13 tests pass 0 explicitly for the fresh-install state.
AppSnapshot testSnapshot({
  int seq = 1,
  Track? current,
  bool playing = false,
  double positionS = 0,
  double durationS = 0,
  int libraryGeneration = 1,
  int albumCount = 0,
  int libraryFolderCount = 1,
  int libraryTrackCount = 0,
  bool restoredFromBackup = false,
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
    trackCount: libraryTrackCount,
    restoredFromBackup: restoredFromBackup,
    folderCount: libraryFolderCount,
  ),
  settingsGeneration: 0,
  collectionsGeneration: 0,
  statsGeneration: 0,
  platform: platform,
);
