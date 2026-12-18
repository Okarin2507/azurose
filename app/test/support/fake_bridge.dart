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

  /// The collections `collections()` returns (WP5.6). Tests can replace it; the default is
  /// empty favorites and playlists.
  CollectionsSnapshot collectionsResult = const CollectionsSnapshot(
    generation: 1,
    liked: <String>[],
    playlists: <PlaylistData>[],
    smart: <SmartPlaylistData>[],
  );

  /// When set, `collections()` throws it (S5/S6 error-state tests).
  Object? collectionsError;

  /// The path `pickCoverImage` returns; null = cancelled.
  String? pickedCoverImage;

  /// The job id `startLyricsBatch` returns.
  int lyricsBatchJobId = 7;

  /// When set, `saveTags` throws it (the tag editor's failure test).
  Object? tagSaveError;

  /// Smart playlists `saveSmartPlaylist` was asked to save, in order.
  final List<SmartPlaylistData> savedSmartPlaylists = <SmartPlaylistData>[];

  /// Tag edits `saveTags` received, in order (the tag editor tests read the draft).
  final List<TagEditDraft> savedTagEdits = <TagEditDraft>[];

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
  ShellSettings shellSettingsValue = const ShellSettings(
    showTitlebar: true,
    sidebarVisible: true,
  );

  /// YouTube Music query results served by the fake (WP10.2 tests).
  bool ytmCompiledValue = true;
  YtmFeed ytmFeedResult = const YtmFeed(shelves: <YtmShelf>[]);
  YtmFeed ytmExploreResult = const YtmFeed(shelves: <YtmShelf>[]);
  YtmLibrary ytmLibraryResult = const YtmLibrary(
    playlists: <YtmPlaylistCard>[],
    albums: <YtmAlbumCard>[],
    artists: <YtmArtistCard>[],
    likedSongs: <YtmTrack>[],
  );
  YtmSearchResults ytmSearchResult = const YtmSearchResults(
    tracks: <YtmTrack>[],
    albums: <YtmAlbumCard>[],
    artists: <YtmArtistCard>[],
    playlists: <YtmPlaylistCard>[],
  );
  YtmCollectionDetail? ytmCollectionResult;
  YtmArtistDetail? ytmArtistResult;
  List<YtmBrowserSource> ytmBrowsers = const <YtmBrowserSource>[];
  Object? ytmError;

  /// Optional responders for continuation / per-query YTM tests (fall back to the fields above).
  YtmFeed Function(String? continuation)? ytmHomeResponder;
  Future<YtmFeed> Function(String? continuation)? ytmHomeAsyncResponder;
  Future<YtmLibrary> Function()? ytmLibraryAsyncResponder;
  YtmFeed Function(String? continuation)? ytmExploreResponder;
  YtmSearchResults Function(
    String query,
    YtmSearchFilter filter,
    String? continuation,
  )?
  ytmSearchResponder;
  YtmCollectionDetail Function(String browseId)? ytmAlbumResponder;
  YtmCollectionDetail Function(String playlistId, String? continuation)?
  ytmPlaylistResponder;
  YtmArtistDetail Function(String browseId)? ytmArtistResponder;

  /// The persisted settings [settings] (bridge) reads and [saveSettings] replaces.
  AppSettings appSettings = AppSettings.defaults();

  /// When set, [saveSettings] throws it (after recording the call) without storing.
  Object? saveSettingsError;

  /// The saved PEQ profiles [peqProfiles] serves; `savePeqProfile` upserts here.
  List<PeqProfile> savedPeqProfiles = <PeqProfile>[];

  /// The live PEQ profile [currentPeqProfile] returns.
  PeqProfile peqCurrent = fakeFlatProfile;

  /// The built-in presets [builtinPeqPresets] serves.
  List<PeqProfile> peqPresets = const <PeqProfile>[
    fakeFlatProfile,
    fakePresetProfile,
  ];

  /// Cover paths by track key, served by [trackCoverPath].
  final Map<String, String?> coverPaths = <String, String?>{};

  /// Thrown by the next `albumsPage` call once its gate completes (a late failed page).
  Object? albumsPageError;

  /// Thrown by the next `tracksPage` call once its gate completes (a late failed page).
  Object? tracksPageError;

  /// When set, `addTracksToPlaylist` waits for it (a drop that outlives its page).
  Completer<void>? addTracksToPlaylistGate;

  /// When set, every `moveInQueue` waits for it (the snackbar ordering test).
  Completer<void>? moveInQueueGate;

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
    return shellSettingsValue;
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

  /// FIFO gates awaited by [setUiState] when non-empty (overlapping write
  /// rollback tests, WP5.17).
  final List<Completer<void>> setUiStateGates = <Completer<void>>[];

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
    await moveInQueueGate?.future;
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
  Future<CollectionsSnapshot> collections() async {
    calls.add(const BridgeCall('collections'));
    final Object? error = collectionsError;
    if (error != null) {
      throw error;
    }
    return collectionsResult;
  }

  @override
  Future<void> pruneMissing(List<String> roots) async {
    calls.add(BridgeCall('pruneMissing', roots));
  }

  @override
  Future<void> deleteAlbums(List<({String name, String artist})> albums) async {
    calls.add(BridgeCall('deleteAlbums', albums));
  }

  @override
  Future<void> createPlaylist(String name) async {
    calls.add(BridgeCall('createPlaylist', name));
  }

  @override
  Future<void> renamePlaylist(int id, String name) async {
    calls.add(BridgeCall('renamePlaylist', '<$id:$name>'));
  }

  @override
  Future<void> addTracksToPlaylist(
    int playlistId,
    List<String> trackIds,
  ) async {
    calls.add(
      BridgeCall('addTracksToPlaylist', '<$playlistId:${trackIds.length}>'),
    );
    await addTracksToPlaylistGate?.future;
  }

  @override
  Future<void> togglePlaylistTracks(
    int playlistId,
    List<String> trackIds,
  ) async {
    calls.add(
      BridgeCall('togglePlaylistTracks', '<$playlistId:${trackIds.length}>'),
    );
  }

  @override
  Future<void> removeTrackFromPlaylist(int playlistId, String trackId) async {
    calls.add(BridgeCall('removeTrackFromPlaylist', '<$playlistId:$trackId>'));
  }

  @override
  Future<void> setPlaylistOrder(int playlistId, List<String> trackIds) async {
    calls.add(
      BridgeCall('setPlaylistOrder', <String, Object>{
        'playlistId': playlistId,
        'trackIds': trackIds,
      }),
    );
  }

  @override
  Future<void> setLikedOrder(List<String> trackIds) async {
    calls.add(BridgeCall('setLikedOrder', trackIds));
  }

  @override
  Future<void> setPlaylistCover({
    required int playlistId,
    required String imagePath,
  }) async {
    calls.add(
      BridgeCall('setPlaylistCover', <String, Object>{
        'playlistId': playlistId,
        'imagePath': imagePath,
      }),
    );
  }

  @override
  Future<void> removePlaylistCover(int playlistId) async {
    calls.add(BridgeCall('removePlaylistCover', playlistId));
  }

  @override
  Future<void> exportPlaylistM3u8({
    required PlaylistExportKind kind,
    int? playlistId,
    required String dest,
  }) async {
    calls.add(
      BridgeCall('exportPlaylistM3u8', <String, Object?>{
        'kind': kind,
        'playlistId': playlistId,
        'dest': dest,
      }),
    );
  }

  @override
  Future<void> exportPlaylistZip({
    required int playlistId,
    required String dest,
  }) async {
    calls.add(
      BridgeCall('exportPlaylistZip', <String, Object>{
        'playlistId': playlistId,
        'dest': dest,
      }),
    );
  }

  @override
  Future<void> toggleLikeTracks(List<String> trackIds) async {
    calls.add(BridgeCall('toggleLikeTracks', trackIds));
  }

  @override
  Future<void> saveSmartPlaylist(SmartPlaylistData playlist) async {
    calls.add(BridgeCall('saveSmartPlaylist', playlist.name));
    savedSmartPlaylists.add(playlist);
  }

  @override
  Future<void> saveTags({
    required List<String> paths,
    String? albumKey,
    required TagEditDraft edit,
  }) async {
    calls.add(BridgeCall('saveTags', '<${paths.length}:${albumKey ?? ""}>'));
    savedTagEdits.add(edit);
    if (tagSaveError != null) {
      throw tagSaveError!;
    }
  }

  @override
  Future<void> setAlbumCoverFromFile({
    required String albumKey,
    required String imagePath,
  }) async {
    calls.add(BridgeCall('setAlbumCoverFromFile', '<$albumKey:$imagePath>'));
  }

  @override
  Future<void> resetAlbumCover(String albumKey) async {
    calls.add(BridgeCall('resetAlbumCover', albumKey));
  }

  @override
  Future<int> startLyricsBatch({
    required List<String> targets,
    required LyricsSaveMode saveMode,
    required bool skipExisting,
  }) async {
    calls.add(
      BridgeCall('startLyricsBatch', '<${targets.length}:${saveMode.name}>'),
    );
    return lyricsBatchJobId;
  }

  @override
  Future<void> cancelLyricsBatch() async {
    calls.add(const BridgeCall('cancelLyricsBatch'));
  }

  @override
  Future<String?> pickCoverImage() =>
      _picked<String?>('pickCoverImage', pickedCoverImage);

  // ---- YouTube Music (WP10.2) ----

  void _throwYtmError() {
    final Object? error = ytmError;
    if (error != null) {
      throw error;
    }
  }

  @override
  Future<bool> ytmCompiled() async {
    calls.add(const BridgeCall('ytmCompiled'));
    return ytmCompiledValue;
  }

  @override
  Future<void> ytmProbeTools() async {
    calls.add(const BridgeCall('ytmProbeTools'));
  }

  @override
  Future<void> ytmImportCookiesFile(String path) async {
    calls.add(BridgeCall('ytmImportCookiesFile', path));
    _throwYtmError();
  }

  @override
  Future<void> ytmImportCookiesHeader(String raw) async {
    calls.add(BridgeCall('ytmImportCookiesHeader', raw));
    _throwYtmError();
  }

  @override
  Future<void> ytmImportCookiesBrowser(List<YtmBrowserSource> sources) async {
    calls.add(BridgeCall('ytmImportCookiesBrowser', sources));
    _throwYtmError();
  }

  @override
  Future<void> ytmSignOut() async {
    calls.add(const BridgeCall('ytmSignOut'));
    _throwYtmError();
  }

  @override
  Future<void> ytmDismissReauthNotice() async {
    calls.add(const BridgeCall('ytmDismissReauthNotice'));
    _throwYtmError();
  }

  @override
  Future<YtmFeed> ytmHome({String? continuation}) async {
    calls.add(BridgeCall('ytmHome', continuation));
    _throwYtmError();
    final Future<YtmFeed> Function(String?)? asyncResponder =
        ytmHomeAsyncResponder;
    if (asyncResponder != null) {
      return asyncResponder(continuation);
    }
    return ytmHomeResponder?.call(continuation) ?? ytmFeedResult;
  }

  @override
  Future<YtmFeed> ytmExplore({String? continuation}) async {
    calls.add(BridgeCall('ytmExplore', continuation));
    _throwYtmError();
    return ytmExploreResponder?.call(continuation) ?? ytmExploreResult;
  }

  @override
  Future<YtmLibrary> ytmLibrary() async {
    calls.add(const BridgeCall('ytmLibrary'));
    _throwYtmError();
    final Future<YtmLibrary> Function()? asyncResponder =
        ytmLibraryAsyncResponder;
    if (asyncResponder != null) {
      return asyncResponder();
    }
    return ytmLibraryResult;
  }

  @override
  Future<YtmSearchResults> ytmSearch({
    required String query,
    required YtmSearchFilter filter,
    String? continuation,
  }) async {
    calls.add(
      BridgeCall('ytmSearch', <String, Object?>{
        'query': query,
        'filter': filter.name,
        'continuation': continuation,
      }),
    );
    _throwYtmError();
    return ytmSearchResponder?.call(query, filter, continuation) ??
        ytmSearchResult;
  }

  @override
  Future<YtmCollectionDetail> ytmAlbumDetail(String browseId) async {
    calls.add(BridgeCall('ytmAlbumDetail', browseId));
    _throwYtmError();
    return ytmAlbumResponder?.call(browseId) ??
        ytmCollectionResult ??
        YtmCollectionDetail(
          browseId: browseId,
          title: '',
          subtitle: '',
          description: '',
          isAlbum: true,
          tracks: const <YtmTrack>[],
        );
  }

  @override
  Future<YtmCollectionDetail> ytmPlaylistDetail(
    String playlistId, {
    String? continuation,
  }) async {
    calls.add(
      BridgeCall('ytmPlaylistDetail', <String, Object?>{
        'playlistId': playlistId,
        'continuation': continuation,
      }),
    );
    _throwYtmError();
    return ytmPlaylistResponder?.call(playlistId, continuation) ??
        ytmCollectionResult ??
        YtmCollectionDetail(
          browseId: playlistId,
          title: '',
          subtitle: '',
          description: '',
          isAlbum: false,
          tracks: const <YtmTrack>[],
        );
  }

  @override
  Future<YtmArtistDetail> ytmArtistDetail(String browseId) async {
    calls.add(BridgeCall('ytmArtistDetail', browseId));
    _throwYtmError();
    return ytmArtistResponder?.call(browseId) ??
        ytmArtistResult ??
        YtmArtistDetail(
          browseId: browseId,
          name: '',
          description: '',
          songs: const <YtmTrack>[],
          albums: const <YtmAlbumCard>[],
          singles: const <YtmAlbumCard>[],
        );
  }

  @override
  Future<void> ytmSetLikeStatus({
    required String videoId,
    required bool liked,
  }) async {
    calls.add(
      BridgeCall('ytmSetLikeStatus', <String, Object>{
        'videoId': videoId,
        'liked': liked,
      }),
    );
    _throwYtmError();
  }

  @override
  Future<List<YtmBrowserSource>> ytmDetectBrowsers() async {
    calls.add(const BridgeCall('ytmDetectBrowsers'));
    _throwYtmError();
    return ytmBrowsers;
  }

  @override
  Future<void> ytmOpenInBrowser(String videoId) async {
    calls.add(BridgeCall('ytmOpenInBrowser', videoId));
    _throwYtmError();
  }

  @override
  Future<void> ytmPlayTracks({
    required List<YtmTrack> tracks,
    required int startIndex,
    required String sourceTitle,
  }) async {
    calls.add(
      BridgeCall('ytmPlayTracks', <String, Object>{
        'tracks': tracks,
        'startIndex': startIndex,
        'sourceTitle': sourceTitle,
      }),
    );
    _throwYtmError();
  }

  @override
  Future<void> ytmPlayNext(YtmTrack track) async {
    calls.add(BridgeCall('ytmPlayNext', track));
    _throwYtmError();
  }

  @override
  Future<void> ytmAddToQueue(YtmTrack track) async {
    calls.add(BridgeCall('ytmAddToQueue', track));
    _throwYtmError();
  }

  @override
  Future<void> ytmStartRadio(YtmTrack track) async {
    calls.add(BridgeCall('ytmStartRadio', track));
    _throwYtmError();
  }

  @override
  Future<void> ytmSetVideoView(bool open) async {
    calls.add(BridgeCall('ytmSetVideoView', open));
    _throwYtmError();
  }

  @override
  Future<void> ytmSetVideoActive(bool on) async {
    calls.add(BridgeCall('ytmSetVideoActive', on));
    _throwYtmError();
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

  /// What the WP5.8 portal pickers return; empty / null simulates cancelling the dialog.
  List<String> pickedFiles = const <String>[];
  String? pickedImportFile;
  String? pickedExportFile;
  List<String> pickedHistoryFiles = const <String>[];

  /// When set, every WP5.8 picker throws it (the typed-path fallback tests).
  Object? pickersError;

  Future<T> _picked<T>(String name, T result, [Object? argument]) async {
    calls.add(BridgeCall(name, argument));
    final Object? error = pickersError;
    if (error != null) {
      throw error;
    }
    return result;
  }

  @override
  Future<List<String>> pickMusicFiles() =>
      _picked<List<String>>('pickMusicFiles', pickedFiles);

  @override
  Future<String?> pickPlaylistImportFile() =>
      _picked<String?>('pickPlaylistImportFile', pickedImportFile);

  @override
  Future<String?> pickBackupExportFile(String suggestedName) =>
      _picked<String?>('pickBackupExportFile', pickedExportFile, suggestedName);

  @override
  Future<String?> pickPlaylistExportFile(
    String suggestedName, {
    required bool isZip,
  }) => _picked<String?>(
    'pickPlaylistExportFile',
    pickedExportFile,
    <String, Object>{'suggestedName': suggestedName, 'isZip': isZip},
  );

  @override
  Future<List<String>> pickListenHistoryFiles() =>
      _picked<List<String>>('pickListenHistoryFiles', pickedHistoryFiles);

  @override
  Future<String?> pickListenExportFile(
    String suggestedName, {
    required bool csv,
  }) =>
      _picked<String?>('pickListenExportFile', pickedExportFile, suggestedName);

  @override
  Future<String?> pickPeqImportFile() =>
      _picked<String?>('pickPeqImportFile', pickedImportFile);

  @override
  Future<String?> pickPeqExportFile(String suggestedName) =>
      _picked<String?>('pickPeqExportFile', pickedExportFile, suggestedName);

  @override
  Future<void> scanFolders(List<String> folders) async {
    calls.add(BridgeCall('scanFolders', folders));
    appSettings = appSettings.copyWith(
      libraryFolders: <String>{
        ...appSettings.libraryFolders,
        ...folders,
      }.toList(growable: false),
    );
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
    if (setUiStateGates.isNotEmpty) {
      await setUiStateGates.removeAt(0).future;
    }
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

  @override
  Future<AppSettings> settings() async {
    calls.add(const BridgeCall('settings'));
    return appSettings;
  }

  @override
  Future<void> saveSettings(AppSettings settings) async {
    calls.add(BridgeCall('saveSettings', settings));
    final Object? error = saveSettingsError;
    if (error != null) {
      throw error;
    }
    appSettings = settings;
    // The shell reads its two switches through shellSettings(); keep them in step.
    shellSettingsValue = ShellSettings(
      showTitlebar: settings.showTitlebar,
      sidebarVisible: settings.sidebarVisible,
    );
    _emitSettingsChanged();
  }

  int _settingsSeq = 0;

  /// Emits a `settingsChanged` event with a rising seq, as the engine's `Settings::Saved`
  /// does after a save lands (the projection store folds it into a generation bump).
  void _emitSettingsChanged() {
    _settingsSeq++;
    emit(
      ProjectionEvent(
        seq: currentSnapshot.seq + _settingsSeq,
        settingsChanged: true,
      ),
    );
  }

  @override
  Future<void> setReplayGain(ReplayGainMode mode) async {
    calls.add(BridgeCall('setReplayGain', mode));
    appSettings = appSettings.copyWith(replayGain: mode);
  }

  @override
  Future<void> setCrossfadeSeconds(int seconds) async {
    calls.add(BridgeCall('setCrossfadeSeconds', seconds));
    appSettings = appSettings.copyWith(crossfadeSeconds: seconds);
  }

  @override
  Future<void> setEqEnabled(bool enabled) async {
    calls.add(BridgeCall('setEqEnabled', enabled));
    appSettings = appSettings.copyWith(eqEnabled: enabled);
    _emitSettingsChanged();
  }

  @override
  Future<void> selectOutput(String device) async {
    calls.add(BridgeCall('selectOutput', device));
    appSettings = appSettings.copyWith(audioDevice: device);
  }

  @override
  Future<void> refreshDevices() async {
    calls.add(const BridgeCall('refreshDevices'));
  }

  @override
  Future<PeqProfile> currentPeqProfile() async {
    calls.add(const BridgeCall('currentPeqProfile'));
    return peqCurrent;
  }

  @override
  Future<List<PeqProfile>> peqProfiles() async {
    calls.add(const BridgeCall('peqProfiles'));
    return List<PeqProfile>.from(savedPeqProfiles);
  }

  @override
  Future<List<PeqProfile>> builtinPeqPresets() async {
    calls.add(const BridgeCall('builtinPeqPresets'));
    return List<PeqProfile>.from(peqPresets);
  }

  @override
  Future<PeqProfile> flatPeqProfile() async {
    calls.add(const BridgeCall('flatProfile'));
    return fakeFlatProfile;
  }

  @override
  Future<PeqCurve> peqResponseCurve(
    PeqProfile profile, {
    int points = 160,
    double minHz = 20,
    double maxHz = 20000,
  }) async {
    calls.add(BridgeCall('peqResponseCurve', profile));
    return PeqCurve(
      points: fakePeqCurve(profile, points: points, minHz: minHz, maxHz: maxHz),
      effectivePreamp: fakeEffectivePreamp(profile),
    );
  }

  /// Gates for [applyPeqProfile]: each call consumes the next gate and waits on it, so a
  /// test can hold an apply in flight while a newer operation lands.
  final List<Completer<void>> peqApplyGates = <Completer<void>>[];

  /// When true, [applyPeqProfile] mimics direct (bit-perfect) output: it emits a
  /// settings-changed event but does not store the profile (the engine refuses it).
  bool peqDirectActive = false;

  /// When set, `savePeqProfile`, `deletePeqProfile` and `importPeqFile` wait on it
  /// before changing anything, so a test can edit the draft while one is in flight.
  Completer<void>? peqProfileOpGate;

  /// Emits a settings-changed event as an external save would (for example a desktop
  /// backup import replacing the live PEQ profile).
  void emitSettingsSaved() => _emitSettingsChanged();

  @override
  Future<void> applyPeqProfile(PeqProfile profile) async {
    calls.add(BridgeCall('applyPeqProfile', profile));
    if (peqApplyGates.isNotEmpty) {
      await peqApplyGates.removeAt(0).future;
    }
    if (peqDirectActive) {
      _emitSettingsChanged();
      return;
    }
    peqCurrent = profile;
  }

  @override
  Future<void> savePeqProfile(PeqProfile profile) async {
    calls.add(BridgeCall('savePeqProfile', profile));
    await peqProfileOpGate?.future;
    final int existing = savedPeqProfiles.indexWhere(
      (PeqProfile saved) =>
          saved.name.toLowerCase() == profile.name.toLowerCase(),
    );
    if (existing >= 0) {
      savedPeqProfiles[existing] = profile;
    } else {
      savedPeqProfiles = <PeqProfile>[...savedPeqProfiles, profile];
    }
    peqCurrent = profile;
    _emitSettingsChanged();
  }

  @override
  Future<void> deletePeqProfile(String name) async {
    calls.add(BridgeCall('deletePeqProfile', name));
    await peqProfileOpGate?.future;
    savedPeqProfiles = savedPeqProfiles
        .where(
          (PeqProfile saved) => saved.name.toLowerCase() != name.toLowerCase(),
        )
        .toList(growable: false);
    if (peqCurrent.name.toLowerCase() == name.toLowerCase()) {
      peqCurrent = peqCurrent.copyWith(name: 'CUSTOM');
    }
  }

  @override
  Future<void> importPeqFile(String path) async {
    calls.add(BridgeCall('importPeqFile', path));
    await peqProfileOpGate?.future;
    peqCurrent = fakeImportedProfile;
    final int existing = savedPeqProfiles.indexWhere(
      (PeqProfile saved) =>
          saved.name.toLowerCase() == fakeImportedProfile.name.toLowerCase(),
    );
    if (existing >= 0) {
      savedPeqProfiles[existing] = fakeImportedProfile;
    } else {
      savedPeqProfiles = <PeqProfile>[...savedPeqProfiles, fakeImportedProfile];
    }
  }

  @override
  Future<void> exportPeqFile(PeqProfile profile, String dest) async {
    calls.add(
      BridgeCall('exportPeqFile', <String, Object>{
        'profile': profile.name,
        'dest': dest,
      }),
    );
  }

  @override
  Future<void> scanReplayGain() async {
    calls.add(const BridgeCall('scanReplayGain'));
  }

  @override
  Future<void> cancelReplayGain() async {
    calls.add(const BridgeCall('cancelReplayGain'));
  }

  @override
  Future<void> resyncCovers() async {
    calls.add(const BridgeCall('resyncCovers'));
  }

  @override
  Future<void> scanFiles(List<String> paths) async {
    calls.add(BridgeCall('scanFiles', paths));
  }

  @override
  Future<void> removeLibraryFolder(String path) async {
    calls.add(BridgeCall('removeLibraryFolder', path));
    appSettings = appSettings.copyWith(
      libraryFolders: appSettings.libraryFolders
          .where((String folder) => folder != path)
          .toList(growable: false),
    );
  }

  @override
  Future<void> exportBackupZip(String dest) async {
    calls.add(BridgeCall('exportBackupZip', dest));
  }

  @override
  Future<void> importBackupZip(String path, {required bool replace}) async {
    calls.add(
      BridgeCall('importBackupZip', <String, Object>{
        'path': path,
        'replace': replace,
      }),
    );
  }

  @override
  Future<void> importPlaylistM3u(String path) async {
    calls.add(BridgeCall('importPlaylistM3u', path));
  }

  @override
  Future<void> importListens(List<String> paths) async {
    calls.add(BridgeCall('importListens', paths));
  }

  @override
  Future<void> exportListens(String dest, {required bool csv}) async {
    calls.add(
      BridgeCall('exportListens', <String, Object>{'dest': dest, 'csv': csv}),
    );
  }

  @override
  Future<void> clearListens() async {
    calls.add(const BridgeCall('clearListens'));
    listensTotalValue = 0;
  }

  /// The count [listensTotal] serves.
  int listensTotalValue = 0;

  @override
  Future<int> listensTotal() async {
    calls.add(const BridgeCall('listensTotal'));
    return listensTotalValue;
  }

  /// The summaries [recapSummary] serves, keyed by compute request id (WP5.7 tests).
  final Map<int, RecapSummary> recapSummaries = <int, RecapSummary>{};

  /// When set, [recapSummary] waits for it (a recap loading test).
  Completer<void>? recapGate;

  /// When true, [computeRecap] or [recapSummary] throws (a stats error test).
  bool failStats = false;

  @override
  Future<void> computeRecap({
    required int request,
    required RecapPeriod period,
  }) async {
    calls.add(
      BridgeCall('computeRecap', <String, Object>{
        'request': request,
        'period': period,
      }),
    );
    if (failStats) {
      throw StateError('computeRecap failed (fake)');
    }
  }

  @override
  Future<RecapSummary?> recapSummary(int request) async {
    calls.add(BridgeCall('recapSummary', request));
    if (failStats) {
      throw StateError('recapSummary failed (fake)');
    }
    final Completer<void>? gate = recapGate;
    if (gate != null) {
      await gate.future;
    }
    return recapSummaries[request];
  }

  /// Every period [markRecapSeen] was called with, in order.
  final List<RecapPeriod> markedRecapSeen = <RecapPeriod>[];

  @override
  Future<void> markRecapSeen(RecapPeriod period) async {
    calls.add(BridgeCall('markRecapSeen', period));
    markedRecapSeen.add(period);
  }

  @override
  Future<void> clearListensSource(ListenSource source) async {
    calls.add(BridgeCall('clearListensSource', source));
  }

  /// WP5.7 test helper: registers [summary] for the last `computeRecap` request and
  /// emits its `RecapReady`, the way the engine answers off-thread.
  void answerLastRecap(RecapSummary summary) {
    final BridgeCall call = calls.lastWhere(
      (BridgeCall c) => c.name == 'computeRecap',
    );
    final int request =
        (call.argument! as Map<String, Object>)['request']! as int;
    recapSummaries[request] = summary;
    emit(
      ProjectionEvent(
        seq: ++_autoSeq,
        recapReady: RecapReady(
          request: request,
          period: summary.period ?? const RecapPeriod.last4Weeks(),
        ),
      ),
    );
  }

  /// WP5.7 test helper: emits a `RecapReady` for [request] without registering a summary.
  void emitRecapReady(
    int request, {
    RecapPeriod period = const RecapPeriod.last4Weeks(),
  }) {
    emit(
      ProjectionEvent(
        seq: ++_autoSeq,
        recapReady: RecapReady(request: request, period: period),
      ),
    );
  }

  /// WP5.7 test helper: emits a `RecapDue` for [period].
  void emitRecapDue(RecapPeriod period) {
    emit(ProjectionEvent(seq: ++_autoSeq, recapDue: period));
  }

  /// WP5.7 test helper: emits a `ListensChanged`.
  void emitListensChanged({required int version, required int count}) {
    emit(
      ProjectionEvent(
        seq: ++_autoSeq,
        listensChanged: ListensChanged(version: version, count: count),
      ),
    );
  }

  /// WP5.7 test helper: emits a `ListenImportDone` with [done]'s report.
  void emitImportDone(ListenImportDone done) {
    emit(ProjectionEvent(seq: ++_autoSeq, listenImportDone: done));
  }

  /// Closes the event stream; call it from `addTearDown`.
  Future<void> dispose() => endEvents();
}

/// The canned flat profile the fake serves (0 dB, five zero-gain bands).
const PeqProfile fakeFlatProfile = PeqProfile(
  name: 'FLAT',
  preamp: 0,
  autoPreamp: true,
  effectivePreamp: 0,
  bands: <PeqBand>[
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.lsq,
      freq: 105,
      gain: 0,
      q: 0.71,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.pk,
      freq: 1000,
      gain: 0,
      q: 1.41,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.hsq,
      freq: 10000,
      gain: 0,
      q: 0.71,
    ),
  ],
);

/// The canned non-flat preset the fake serves, with a visible bump at 1 kHz.
const PeqProfile fakePresetProfile = PeqProfile(
  name: 'HARMAN',
  preamp: -5.5,
  autoPreamp: true,
  effectivePreamp: -5.5,
  bands: <PeqBand>[
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.lsq,
      freq: 105,
      gain: 5.5,
      q: 0.71,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.pk,
      freq: 1000,
      gain: 3,
      q: 1.41,
    ),
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.hsq,
      freq: 10000,
      gain: -1,
      q: 0.71,
    ),
  ],
);

/// The profile [FakeBridge.importPeqFile] pretends an APO file contained.
const PeqProfile fakeImportedProfile = PeqProfile(
  name: 'Imported',
  preamp: -3,
  autoPreamp: false,
  effectivePreamp: -3,
  bands: <PeqBand>[
    PeqBand(
      enabled: true,
      filterType: PeqFilterType.pk,
      freq: 250,
      gain: 4,
      q: 1.2,
    ),
  ],
);

/// The fake's auto-preamp computation, mirroring the core rule: headroom under the peak
/// of the summed (preamp-excluded) curve, rounded down to the next 0.1 dB.
double fakeEffectivePreamp(PeqProfile profile) {
  if (!profile.autoPreamp) {
    return math.max(-24.0, math.min(12.0, profile.preamp));
  }
  // The core probes band centers and a 400-point sweep; the fake's own curve peak over
  // its sampled points is the same quantity at fake fidelity.
  double peak = 0;
  for (final PeqCurvePoint point in fakePeqCurve(profile, points: 400)) {
    peak = math.max(peak, point.db);
  }
  if (peak <= 0.05) {
    return 0;
  }
  final double db = -((peak * 10).ceil() / 10);
  return math.max(-24.0, math.min(0.0, db));
}

/// A deterministic stand-in for the Rust response curve: log-spaced points, each enabled
/// peaking/shelf band a Gaussian bump in log-frequency (preamp excluded, like Rust).
List<PeqCurvePoint> fakePeqCurve(
  PeqProfile profile, {
  int points = 160,
  double minHz = 20,
  double maxHz = 20000,
}) {
  final double lo = math.log(minHz);
  final double hi = math.log(maxHz);
  return List<PeqCurvePoint>.generate(points, (int i) {
    final double t = points <= 1 ? 0 : i / (points - 1);
    final double freq = math.exp(lo + (hi - lo) * t);
    double db = 0;
    for (final PeqBand band in profile.bands) {
      if (!band.enabled || !band.filterType.usesGain) {
        continue;
      }
      final double sigma = math.log(2) / (2 * band.q);
      final double d = math.log(freq) - math.log(band.freq);
      db += band.gain * math.exp(-(d * d) / (2 * sigma * sigma));
    }
    return PeqCurvePoint(freqHz: freq, db: db);
  }, growable: false);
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
  bool ytmCompiled = false,
  YtmAuthState ytmAuth = YtmAuthState.signedOut,
  String? ytmResolving,
  YtmVideoInfo ytmVideo = YtmVideoInfo.none,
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
  ytmCompiled: ytmCompiled,
  ytmAuth: ytmAuth,
  ytmResolving: ytmResolving,
  ytmVideo: ytmVideo,
);
