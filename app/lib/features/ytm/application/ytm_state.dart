/// Pure state and merge helpers for the YouTube Music feature (WP10.2c, D-28).
///
/// No providers and no bridge calls live here; the controllers in this folder mutate
/// these immutable states, and the presentation layer only reads them.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter/services.dart';

/// What went wrong in a YouTube Music operation, in UI-actionable terms.
enum YtmErrorKind {
  disabled,
  notSignedIn,
  authExpired,
  offline,
  unsupported,
  cancelled,
  generic,
}

/// Maps a thrown bridge or platform error to the YouTube Music failure vocabulary.
YtmErrorKind ytmErrorKindOf(Object error) {
  if (error is PlatformException && error.code == 'webview2_unavailable') {
    return YtmErrorKind.unsupported;
  }
  return switch (ytmBridgeErrorKind(error)) {
    YtmBridgeErrorKind.disabled => YtmErrorKind.disabled,
    YtmBridgeErrorKind.notSignedIn => YtmErrorKind.notSignedIn,
    YtmBridgeErrorKind.authExpired => YtmErrorKind.authExpired,
    YtmBridgeErrorKind.offline => YtmErrorKind.offline,
    YtmBridgeErrorKind.unsupported => YtmErrorKind.unsupported,
    YtmBridgeErrorKind.cancelled => YtmErrorKind.cancelled,
    YtmBridgeErrorKind.other => YtmErrorKind.generic,
  };
}

/// Whether [kind] means the request was superseded and should be ignored silently.
bool isCancelledYtmError(YtmErrorKind? kind) => kind == YtmErrorKind.cancelled;

/// The three browse sections of the YouTube Music destination.
enum YtmSection { home, explore, library }

/// Which kind of collection page a `/ytm/collection/:browseId` route shows.
enum YtmCollectionKind {
  album,
  playlist;

  /// The route's `kind=` query value. When the query is absent, YouTube Music's
  /// `MPREb_…` album browse ids are recognised; anything else is a playlist.
  static YtmCollectionKind fromQuery(String? value, {String? browseId}) {
    if (value == 'album') {
      return YtmCollectionKind.album;
    }
    if (value == 'playlist') {
      return YtmCollectionKind.playlist;
    }
    return browseId != null && browseId.startsWith('MPREb_')
        ? YtmCollectionKind.album
        : YtmCollectionKind.playlist;
  }
}

/// The search chips: All queries every bridge filter and merges the pages.
enum YtmSearchScope { all, songs, albums, artists, playlists }

extension YtmSearchScopeFilters on YtmSearchScope {
  /// The bridge filters this scope requests (one, or all four for [all]).
  List<YtmSearchFilter> get filters => switch (this) {
    YtmSearchScope.all => YtmSearchFilter.values,
    YtmSearchScope.songs => const <YtmSearchFilter>[YtmSearchFilter.songs],
    YtmSearchScope.albums => const <YtmSearchFilter>[YtmSearchFilter.albums],
    YtmSearchScope.artists => const <YtmSearchFilter>[YtmSearchFilter.artists],
    YtmSearchScope.playlists => const <YtmSearchFilter>[
      YtmSearchFilter.playlists,
    ],
  };
}

/// One remote page: what is loaded so far, whether more is coming and the last failure.
final class YtmRemote<T> {
  const YtmRemote({
    this.value,
    this.loading = false,
    this.error,
    this.continuation,
  });

  final T? value;
  final bool loading;
  final YtmErrorKind? error;
  final String? continuation;

  bool get hasMore => continuation != null && continuation!.isNotEmpty;

  YtmRemote<T> copyWith({
    T? value,
    bool? loading,
    YtmErrorKind? error,
    bool clearError = false,
    String? continuation,
    bool clearContinuation = false,
  }) => YtmRemote<T>(
    value: value ?? this.value,
    loading: loading ?? this.loading,
    error: clearError ? null : (error ?? this.error),
    continuation: clearContinuation
        ? null
        : (continuation ?? this.continuation),
  );
}

/// The YouTube Music search state (query, debounced page, scope and continuations).
final class YtmSearchState {
  const YtmSearchState({
    this.query = '',
    this.submitted = '',
    this.scope = YtmSearchScope.all,
    this.results,
    this.loading = false,
    this.loadingMore = false,
    this.error,
    this.continuations = const <YtmSearchFilter, String?>{},
  });

  /// The field text as typed.
  final String query;

  /// The trimmed query the current/last page belongs to.
  final String submitted;

  final YtmSearchScope scope;

  /// The merged page for [scope]; null before the first page or after a new query.
  final YtmSearchResults? results;

  final bool loading;
  final bool loadingMore;
  final YtmErrorKind? error;

  /// Per-filter continuation tokens (only filters with more pages carry a non-null value).
  final Map<YtmSearchFilter, String?> continuations;

  bool get active => query.trim().isNotEmpty;

  bool get hasMore => continuations.values.any(
    (String? token) => token != null && token.isNotEmpty,
  );

  YtmSearchState copyWith({
    String? query,
    String? submitted,
    YtmSearchScope? scope,
    YtmSearchResults? results,
    bool clearResults = false,
    bool? loading,
    bool? loadingMore,
    YtmErrorKind? error,
    bool clearError = false,
    Map<YtmSearchFilter, String?>? continuations,
  }) => YtmSearchState(
    query: query ?? this.query,
    submitted: submitted ?? this.submitted,
    scope: scope ?? this.scope,
    results: clearResults ? null : (results ?? this.results),
    loading: loading ?? this.loading,
    loadingMore: loadingMore ?? this.loadingMore,
    error: clearError ? null : (error ?? this.error),
    continuations: continuations ?? this.continuations,
  );
}

/// The main YTM destination state: the three sections, their pages and search.
final class YtmFeedState {
  const YtmFeedState({
    this.section = YtmSection.home,
    this.home = const YtmRemote<List<YtmShelf>>(),
    this.explore = const YtmRemote<List<YtmShelf>>(),
    this.library = const YtmRemote<YtmLibrary>(),
    this.search = const YtmSearchState(),
  });

  final YtmSection section;
  final YtmRemote<List<YtmShelf>> home;
  final YtmRemote<List<YtmShelf>> explore;
  final YtmRemote<YtmLibrary> library;
  final YtmSearchState search;

  YtmFeedState copyWith({
    YtmSection? section,
    YtmRemote<List<YtmShelf>>? home,
    YtmRemote<List<YtmShelf>>? explore,
    YtmRemote<YtmLibrary>? library,
    YtmSearchState? search,
  }) => YtmFeedState(
    section: section ?? this.section,
    home: home ?? this.home,
    explore: explore ?? this.explore,
    library: library ?? this.library,
    search: search ?? this.search,
  );
}

/// The opened collection / artist pages and the locally known liked video ids.
final class YtmDetailState {
  const YtmDetailState({
    this.collections = const <String, YtmRemote<YtmCollectionDetail>>{},
    this.artists = const <String, YtmRemote<YtmArtistDetail>>{},
    this.likedVideoIds = const <String>{},
  });

  final Map<String, YtmRemote<YtmCollectionDetail>> collections;
  final Map<String, YtmRemote<YtmArtistDetail>> artists;

  /// Video ids liked in this session (seeded by the signed-in library's liked songs).
  final Set<String> likedVideoIds;

  YtmDetailState copyWith({
    Map<String, YtmRemote<YtmCollectionDetail>>? collections,
    Map<String, YtmRemote<YtmArtistDetail>>? artists,
    Set<String>? likedVideoIds,
  }) => YtmDetailState(
    collections: collections ?? this.collections,
    artists: artists ?? this.artists,
    likedVideoIds: likedVideoIds ?? this.likedVideoIds,
  );
}

/// YouTube Music sign-in dialog / banner state.
final class YtmAuthUiState {
  const YtmAuthUiState({
    this.browsers = const <YtmBrowserSource>[],
    this.detectingBrowsers = false,
    this.submitting = false,
    this.error,
    this.connectBannerDismissed = false,
  });

  /// Detected desktop browsers (empty off Linux or when none were found).
  final List<YtmBrowserSource> browsers;
  final bool detectingBrowsers;

  /// A sign-in/import/sign-out command is being sent.
  final bool submitting;

  /// The last structured failure, cleared when the next action starts.
  final YtmErrorKind? error;

  /// The persisted `YtmConnectBannerDismissed` setting.
  final bool connectBannerDismissed;

  YtmAuthUiState copyWith({
    List<YtmBrowserSource>? browsers,
    bool? detectingBrowsers,
    bool? submitting,
    YtmErrorKind? error,
    bool clearError = false,
    bool? connectBannerDismissed,
  }) => YtmAuthUiState(
    browsers: browsers ?? this.browsers,
    detectingBrowsers: detectingBrowsers ?? this.detectingBrowsers,
    submitting: submitting ?? this.submitting,
    error: clearError ? null : (error ?? this.error),
    connectBannerDismissed:
        connectBannerDismissed ?? this.connectBannerDismissed,
  );
}

List<T> _distinctBy<T>(Iterable<T> items, String Function(T item) key) {
  final Set<String> seen = <String>{};
  final List<T> out = <T>[];
  for (final T item in items) {
    if (seen.add(key(item))) {
      out.add(item);
    }
  }
  return out;
}

/// Merges one or more search pages into one deduplicated result set.
YtmSearchResults combineSearchResults(Iterable<YtmSearchResults> pages) {
  final List<YtmTrack> tracks = <YtmTrack>[];
  final List<YtmAlbumCard> albums = <YtmAlbumCard>[];
  final List<YtmArtistCard> artists = <YtmArtistCard>[];
  final List<YtmPlaylistCard> playlists = <YtmPlaylistCard>[];
  for (final YtmSearchResults page in pages) {
    tracks.addAll(page.tracks);
    albums.addAll(page.albums);
    artists.addAll(page.artists);
    playlists.addAll(page.playlists);
  }
  return YtmSearchResults(
    tracks: _distinctBy(tracks, (YtmTrack t) => t.videoId),
    albums: _distinctBy(albums, (YtmAlbumCard a) => a.browseId),
    artists: _distinctBy(artists, (YtmArtistCard a) => a.browseId),
    playlists: _distinctBy(playlists, (YtmPlaylistCard p) => p.browseId),
  );
}

/// Appends a playlist continuation page's tracks to [base], keeping its header metadata.
YtmCollectionDetail mergeCollectionDetail(
  YtmCollectionDetail base,
  YtmCollectionDetail page,
) => YtmCollectionDetail(
  browseId: base.browseId,
  title: base.title,
  subtitle: base.subtitle,
  description: base.description,
  thumbnailUrl: base.thumbnailUrl,
  year: base.year,
  isAlbum: base.isAlbum,
  artistBrowseId: base.artistBrowseId,
  tracks: _distinctBy(<YtmTrack>[
    ...base.tracks,
    ...page.tracks,
  ], (YtmTrack t) => t.videoId),
  continuation: page.continuation,
);

String _shelfItemKey(YtmShelfItem item) => switch (item.kind) {
  YtmShelfItemKind.track => 'track:${item.track?.videoId ?? ''}',
  YtmShelfItemKind.album => 'album:${item.album?.browseId ?? ''}',
  YtmShelfItemKind.artist => 'artist:${item.artist?.browseId ?? ''}',
  YtmShelfItemKind.playlist => 'playlist:${item.playlist?.browseId ?? ''}',
};

List<YtmShelfItem> _distinctShelfItems(Iterable<YtmShelfItem> items) {
  final Set<String> seen = <String>{};
  return <YtmShelfItem>[
    for (final YtmShelfItem item in items)
      if (seen.add(_shelfItemKey(item))) item,
  ];
}

/// Merges continuation shelves by title and drops duplicate items.
List<YtmShelf> mergeYtmShelves(
  List<YtmShelf> existing,
  List<YtmShelf> incoming,
) {
  final List<YtmShelf> merged = List<YtmShelf>.of(existing);
  final Map<String, int> indexByTitle = <String, int>{};
  for (int i = 0; i < merged.length; i++) {
    indexByTitle.putIfAbsent(merged[i].title, () => i);
  }
  for (final YtmShelf shelf in incoming) {
    final int? index = indexByTitle[shelf.title];
    if (index == null) {
      indexByTitle[shelf.title] = merged.length;
      merged.add(
        YtmShelf(title: shelf.title, items: _distinctShelfItems(shelf.items)),
      );
      continue;
    }
    final YtmShelf base = merged[index];
    final Set<String> seen = base.items.map(_shelfItemKey).toSet();
    final List<YtmShelfItem> items = List<YtmShelfItem>.of(base.items);
    for (final YtmShelfItem item in shelf.items) {
      if (seen.add(_shelfItemKey(item))) {
        items.add(item);
      }
    }
    if (items.length != base.items.length) {
      merged[index] = YtmShelf(title: base.title, items: items);
    }
  }
  return merged;
}
