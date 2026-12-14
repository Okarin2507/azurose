/// Global search state types (UX_SPEC §4.5 S8, §5.5 pain point 4, §8.1 S8):
/// the query, the last completed answer (and which query it belongs to),
/// the type filter, the expanded groups and the recent searches. Split from
/// `search_controller.dart` for the §3.8 file-size rule; the notifier there
/// owns debouncing, cancellation and persistence.
library;

import 'package:azurose/core/bridge/bridge.dart';

/// Rows a collapsed group shows first (§4.5: 8 / 6 / 5 / 5); expanding a
/// group shows the whole returned list (up to the engine caps).
const int searchInitialTrackHits = 8;
const int searchInitialAlbumHits = 6;
const int searchInitialArtistHits = 5;
const int searchInitialPlaylistHits = 5;

/// The type chips of §4.5. The YouTube Music chip and group are reserved
/// slots (§2.6) and stay hidden until P10, so no YTM value exists yet.
enum SearchTypeFilter { all, tracks, albums, artists, playlists }

/// One result group, in display order (§4.5: Tracks, Albums, Artists,
/// Playlists; the reserved YTM group would follow Playlists).
enum SearchHitKind { track, album, artist, playlist }

/// What activating a hit does (UX_SPEC §9.3).
enum SearchActivation { play, queue, playNext }

/// The confirmation texts for queue / play-next, built by the caller from
/// its localisations (the `CatalogueCommands` pattern).
typedef SearchConfirmations = ({
  String Function(int count) playsNext,
  String Function(int count) addedToQueue,
});

/// One visible hit: its kind plus the row it renders and acts on.
final class SearchHitRef {
  const SearchHitRef({
    required this.kind,
    this.track,
    this.trackIndex,
    this.album,
    this.artist,
    this.playlist,
  });

  final SearchHitKind kind;

  /// Set for [SearchHitKind.track]; [trackIndex] is its index in the whole
  /// returned track list (the Play start), not the visible position.
  final TrackRow? track;
  final int? trackIndex;

  final AlbumSummary? album;
  final ArtistSummary? artist;
  final PlaylistHit? playlist;

  /// Stable identity for focus nodes and keys.
  String get id => switch (kind) {
    SearchHitKind.track => 'track:${track!.key}',
    SearchHitKind.album => 'album:${album!.key}',
    SearchHitKind.artist => 'artist:${artist!.key}',
    SearchHitKind.playlist => 'playlist:${playlist!.id}',
  };
}

/// The search page and title-bar field share this state (§2.5).
final class SearchState {
  const SearchState({
    required this.query,
    this.results,
    this.resultsQuery,
    this.pending = false,
    this.showProgress = false,
    this.failed = false,
    this.filter = SearchTypeFilter.all,
    this.expanded = const <SearchHitKind>{},
    this.recents = const <String>[],
  });

  /// The field text as typed (the engine query is its trim).
  final String query;

  /// The last completed answer; kept while a new query is in flight (§8.1).
  final SearchResults? results;

  /// The trimmed query [results] belongs to (round-1 blocker: Enter must
  /// never act on an earlier query's hits). Null until the first answer.
  final String? resultsQuery;
  final bool pending;

  /// True once a search has been pending for over 300 ms (§8.1).
  final bool showProgress;

  /// The last search failed; the page shows the error state with a retry.
  final bool failed;

  final SearchTypeFilter filter;

  /// Groups expanded past their first screenful (§4.5 "Show all").
  final Set<SearchHitKind> expanded;

  /// Recent searches, newest first (UI state, §6.6).
  final List<String> recents;

  /// The trimmed engine query.
  String get trimmedQuery => query.trim();

  bool get isIdle => trimmedQuery.isEmpty;

  SearchState copyWith({
    String? query,
    SearchResults? results,
    String? resultsQuery,
    bool clearResults = false,
    bool? pending,
    bool? showProgress,
    bool? failed,
    SearchTypeFilter? filter,
    Set<SearchHitKind>? expanded,
    List<String>? recents,
  }) => SearchState(
    query: query ?? this.query,
    results: clearResults ? null : (results ?? this.results),
    resultsQuery: clearResults ? null : (resultsQuery ?? this.resultsQuery),
    pending: pending ?? this.pending,
    showProgress: showProgress ?? this.showProgress,
    failed: failed ?? this.failed,
    filter: filter ?? this.filter,
    expanded: expanded ?? this.expanded,
    recents: recents ?? this.recents,
  );
}

/// The hits the page shows, flattened in display order: the type filter and
/// each group's expanded/collapsed cap applied (§4.5). This one list drives
/// the rows, the top hit and the arrow-key traversal, so they cannot drift.
List<SearchHitRef> visibleSearchHits(SearchState state) {
  final SearchResults? results = state.results;
  if (results == null) {
    return const <SearchHitRef>[];
  }
  bool want(SearchHitKind kind) => switch ((state.filter, kind)) {
    (SearchTypeFilter.all, _) => true,
    (SearchTypeFilter.tracks, SearchHitKind.track) => true,
    (SearchTypeFilter.albums, SearchHitKind.album) => true,
    (SearchTypeFilter.artists, SearchHitKind.artist) => true,
    (SearchTypeFilter.playlists, SearchHitKind.playlist) => true,
    _ => false,
  };
  final List<SearchHitRef> hits = <SearchHitRef>[];
  void addGroup<T>(
    SearchHitKind kind,
    List<T> items,
    int initialCap,
    SearchHitRef Function(T item, int index) make,
  ) {
    if (!want(kind)) {
      return;
    }
    final int end = state.expanded.contains(kind)
        ? items.length
        : items.length.clamp(0, initialCap);
    for (int i = 0; i < end; i++) {
      hits.add(make(items[i], i));
    }
  }

  addGroup(
    SearchHitKind.track,
    results.tracks,
    searchInitialTrackHits,
    (TrackRow track, int i) =>
        SearchHitRef(kind: SearchHitKind.track, track: track, trackIndex: i),
  );
  addGroup(
    SearchHitKind.album,
    results.albums,
    searchInitialAlbumHits,
    (AlbumSummary album, _) =>
        SearchHitRef(kind: SearchHitKind.album, album: album),
  );
  addGroup(
    SearchHitKind.artist,
    results.artists,
    searchInitialArtistHits,
    (ArtistSummary artist, _) =>
        SearchHitRef(kind: SearchHitKind.artist, artist: artist),
  );
  addGroup(
    SearchHitKind.playlist,
    results.playlists,
    searchInitialPlaylistHits,
    (PlaylistHit playlist, _) =>
        SearchHitRef(kind: SearchHitKind.playlist, playlist: playlist),
  );
  return hits;
}
