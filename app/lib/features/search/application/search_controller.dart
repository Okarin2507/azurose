/// Global search state (UX_SPEC §4.5 S8, §5.5 pain point 4, §8.1 S8).
///
/// Type-ahead is debounced and cancelled-and-replaced per keystroke: every
/// query change bumps a generation, so a late bridge answer for an older
/// query is dropped. Previous results stay visible while the new page is in
/// flight, with the progress line after 300 ms (§8.1). Recent searches are
/// UI state (`ui.search.recents`, GAP-U1 — never a Settings field, §6.6).
library;

import 'dart:async';
import 'dart:convert';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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
    GlobalSearchController.initialTrackHits,
    (TrackRow track, int i) =>
        SearchHitRef(kind: SearchHitKind.track, track: track, trackIndex: i),
  );
  addGroup(
    SearchHitKind.album,
    results.albums,
    GlobalSearchController.initialAlbumHits,
    (AlbumSummary album, _) =>
        SearchHitRef(kind: SearchHitKind.album, album: album),
  );
  addGroup(
    SearchHitKind.artist,
    results.artists,
    GlobalSearchController.initialArtistHits,
    (ArtistSummary artist, _) =>
        SearchHitRef(kind: SearchHitKind.artist, artist: artist),
  );
  addGroup(
    SearchHitKind.playlist,
    results.playlists,
    GlobalSearchController.initialPlaylistHits,
    (PlaylistHit playlist, _) =>
        SearchHitRef(kind: SearchHitKind.playlist, playlist: playlist),
  );
  return hits;
}

/// The folded artist key for one artist [name], or null when the name is a
/// collaboration the engine splits into several artists (`A & B`, `A, B`,
/// `(feat. B)`): those have no single key, and the bridge offers no
/// name-to-key query, so Go-to-artist stays hidden for them. Mirrors the
/// engine's 1.0 identity (see `libraryArtistKey` in `features/library`,
/// which a feature may not import past its barrel).
String? searchArtistKeyFor(String name) {
  final String trimmed = name.trim();
  if (trimmed.isEmpty) {
    return 'unknown artist';
  }
  if (RegExp(
    r'[&＆+,，;；/／、×]|\b(?:feat|ft)\.',
    caseSensitive: false,
  ).hasMatch(trimmed)) {
    return null;
  }
  return trimmed.toLowerCase();
}

/// Holds the query, the debounced bridge search, the type filter, the
/// expanded groups and the recent searches.
final class GlobalSearchController extends Notifier<SearchState> {
  /// Rows a collapsed group shows first (§4.5: 8 / 6 / 5 / 5).
  static const int initialTrackHits = 8;
  static const int initialAlbumHits = 6;
  static const int initialArtistHits = 5;
  static const int initialPlaylistHits = 5;

  /// The UI-state key of the recent searches (GAP-U1, §6.6).
  static const String recentsKey = 'ui.search.recents';

  /// At most this many recent searches are kept (§4.5: up to 10).
  static const int maxRecents = 10;

  /// Type-ahead debounce; a test may shorten it on the notifier instance.
  Duration debounceDuration = const Duration(milliseconds: 200);

  /// How long a search may pend before the progress line shows (§8.1).
  Duration progressAfter = const Duration(milliseconds: 300);

  Timer? _debounce;
  Timer? _progressTimer;
  int _generation = 0;
  bool _disposed = false;

  @override
  SearchState build() {
    ref.onDispose(() {
      _disposed = true;
      _generation++;
      _debounce?.cancel();
      _progressTimer?.cancel();
    });
    // A library change invalidates the cached answer: re-run the query.
    ref.listen<int>(libraryGenerationProvider, (int? previous, int next) {
      if (next == 0 || state.isIdle || state.pending) {
        return;
      }
      unawaited(retry());
    });
    unawaited(_loadRecents());
    return const SearchState(query: '');
  }

  /// Applies new field text: schedules a debounced search, or returns to
  /// the idle (recent-searches) state for an empty query.
  void setQuery(String raw) {
    if (raw == state.query) {
      return;
    }
    final String previousTrimmed = state.trimmedQuery;
    _generation++;
    _debounce?.cancel();
    _progressTimer?.cancel();
    final String trimmed = raw.trim();
    if (trimmed.isEmpty) {
      state = state.copyWith(
        query: raw,
        clearResults: true,
        pending: false,
        showProgress: false,
        failed: false,
        expanded: const <SearchHitKind>{},
      );
      return;
    }
    state = state.copyWith(
      query: raw,
      pending: true,
      showProgress: false,
      failed: false,
      expanded: trimmed == previousTrimmed
          ? state.expanded
          : const <SearchHitKind>{},
    );
    final int generation = _generation;
    _debounce = Timer(debounceDuration, () {
      if (!_disposed) {
        unawaited(_runSearch());
      }
    });
    _progressTimer = Timer(progressAfter, () {
      if (!_disposed &&
          generation == _generation &&
          state.pending &&
          !state.isIdle) {
        state = state.copyWith(showProgress: true);
      }
    });
  }

  /// Re-runs the current query now (the error state's "Try again", and the
  /// library-generation reload).
  Future<void> retry() async {
    if (state.isIdle) {
      return;
    }
    _debounce?.cancel();
    state = state.copyWith(pending: true, failed: false);
    await _runSearch();
  }

  Future<void> _runSearch() async {
    final int generation = _generation;
    final String query = state.trimmedQuery;
    if (query.isEmpty) {
      return;
    }
    try {
      final SearchResults results = await ref
          .read(bridgeProvider)
          .search(query);
      if (_disposed || generation != _generation) {
        return;
      }
      _progressTimer?.cancel();
      state = state.copyWith(
        results: results,
        pending: false,
        showProgress: false,
        failed: false,
      );
    } on Object catch (error) {
      if (_disposed || generation != _generation) {
        return;
      }
      _progressTimer?.cancel();
      debugPrint('GlobalSearchController.search failed: $error');
      state = state.copyWith(pending: false, showProgress: false, failed: true);
    }
  }

  /// Selects the type chip (§4.5). The reserved YTM chip stays hidden (§2.6).
  void setFilter(SearchTypeFilter filter) {
    if (filter != state.filter) {
      state = state.copyWith(filter: filter);
    }
  }

  /// Expands one group past its first screenful ("Show all", §4.5).
  void toggleGroup(SearchHitKind kind) {
    final Set<SearchHitKind> next = <SearchHitKind>{...state.expanded};
    if (!next.remove(kind)) {
      next.add(kind);
    }
    state = state.copyWith(expanded: next);
  }

  /// Records [raw] as the newest recent search (cap 10, case-insensitive
  /// dedupe), persisted as UI state. Called when a hit is activated or
  /// opened, never while merely typing.
  void recordRecent(String raw) {
    final String trimmed = raw.trim();
    if (trimmed.isEmpty) {
      return;
    }
    final String folded = trimmed.toLowerCase();
    final List<String> next = <String>[
      trimmed,
      for (final String recent in state.recents)
        if (recent.toLowerCase() != folded) recent,
    ].take(maxRecents).toList(growable: false);
    if (next.length == state.recents.length &&
        next.asMap().entries.every(
          (MapEntry<int, String> entry) =>
              entry.value == state.recents[entry.key],
        )) {
      return;
    }
    state = state.copyWith(recents: next);
    _saveRecents();
  }

  /// Removes one recent search (any casing) and persists the list.
  void removeRecent(String raw) {
    final String folded = raw.trim().toLowerCase();
    final List<String> next = state.recents
        .where((String recent) => recent.toLowerCase() != folded)
        .toList(growable: false);
    if (next.length == state.recents.length) {
      return;
    }
    state = state.copyWith(recents: next);
    _saveRecents();
  }

  /// Clears every recent search and persists the empty list.
  void clearRecents() {
    if (state.recents.isEmpty) {
      return;
    }
    state = state.copyWith(recents: const <String>[]);
    _saveRecents();
  }

  Future<void> _loadRecents() async {
    try {
      final Map<String, String> stored = await ref
          .read(bridgeProvider)
          .uiState();
      if (_disposed) {
        return;
      }
      final String? json = stored[recentsKey];
      if (json == null) {
        return;
      }
      final Object? decoded = jsonDecode(json);
      if (decoded is! List) {
        return;
      }
      final List<String> recents = decoded
          .whereType<String>()
          .map((String value) => value.trim())
          .where((String value) => value.isNotEmpty)
          .take(maxRecents)
          .toList(growable: false);
      if (!_disposed) {
        state = state.copyWith(recents: recents);
      }
    } on Object catch (error) {
      // A malformed or unreadable UI-state store must not break search.
      debugPrint('GlobalSearchController._loadRecents failed: $error');
    }
  }

  void _saveRecents() {
    final String json = jsonEncode(state.recents);
    unawaited(
      ref
          .read(bridgeProvider)
          .setUiState(<String, String?>{recentsKey: json})
          .catchError((Object error) {
            debugPrint('GlobalSearchController._saveRecents failed: $error');
          }),
    );
  }
}

/// Global search state (query, debounced results, filter, recents).
final NotifierProvider<GlobalSearchController, SearchState>
searchControllerProvider =
    NotifierProvider<GlobalSearchController, SearchState>(
      GlobalSearchController.new,
      // A failed UI-state load must not retry-loop behind the field (§3.8).
      retry: (int retryCount, Object error) => null,
      name: 'search',
    );
