/// The YouTube Music destination controller (WP10.2c): Home, Explore, Library
/// (liked songs + saved playlists/albums/artists), debounced multi-filter Search
/// with continuations, and auth-epoch refresh.
///
/// Dumb widgets read [ytmFeedControllerProvider]; every network call goes through
/// the typed `YtmBridge` methods, never local library/playlist mutations (D-30).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/ytm/application/ytm_detail_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Home / Explore / Library / Search for the YouTube Music destination.
final class YtmFeedController extends Notifier<YtmFeedState> {
  bool _disposed = false;
  Timer? _searchDebounce;
  int _searchGeneration = 0;
  int? _authEpoch;
  final Map<YtmSection, int> _sectionGenerations = <YtmSection, int>{};

  /// Type-ahead debounce; a test may shorten it on the notifier instance.
  Duration searchDebounceDuration = const Duration(milliseconds: 300);

  @override
  YtmFeedState build() {
    ref.onDispose(() {
      _disposed = true;
      _searchDebounce?.cancel();
      _searchGeneration++;
      _sectionGenerations.clear();
    });
    _authEpoch = ref.read(projectionProvider).ytmAuth.authEpoch;
    ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      final int epoch = next.ytmAuth.authEpoch;
      if (epoch != _authEpoch) {
        _authEpoch = epoch;
        _onAuthChanged();
      }
    });
    return const YtmFeedState();
  }

  bool get _signedIn => ref.read(projectionProvider).ytmAuth.signedIn;

  int _bumpSectionGeneration(YtmSection section) {
    final int next = (_sectionGenerations[section] ?? 0) + 1;
    _sectionGenerations[section] = next;
    return next;
  }

  int _sectionGeneration(YtmSection section) =>
      _sectionGenerations[section] ?? 0;

  void _onAuthChanged() {
    if (_disposed) {
      return;
    }
    _searchDebounce?.cancel();
    _searchGeneration++;
    for (final YtmSection section in YtmSection.values) {
      _bumpSectionGeneration(section);
    }
    state = YtmFeedState(section: state.section);
    if (ref.read(ytmEnabledProvider)) {
      ensureSection();
    }
  }

  /// Currently visible section from the projection store.
  void selectSection(YtmSection section) {
    if (state.section != section) {
      state = state.copyWith(section: section);
    }
    ensureSection();
  }

  /// Loads the visible section the first time it is shown (or after an auth change).
  void ensureSection() {
    if (_disposed) {
      return;
    }
    switch (state.section) {
      case YtmSection.home:
        if (state.home.value == null && !state.home.loading) {
          unawaited(loadHome(refresh: true));
        }
      case YtmSection.explore:
        if (state.explore.value == null && !state.explore.loading) {
          unawaited(loadExplore(refresh: true));
        }
      case YtmSection.library:
        if (_signedIn &&
            state.library.value == null &&
            !state.library.loading) {
          unawaited(loadLibrary(refresh: true));
        }
    }
  }

  /// Reloads the visible section (the error state's retry / refresh).
  Future<void> reloadSection() => switch (state.section) {
    YtmSection.home => loadHome(refresh: true),
    YtmSection.explore => loadExplore(refresh: true),
    YtmSection.library => loadLibrary(refresh: true),
  };

  /// One page of Home; [refresh] replaces the shelves, otherwise appends the continuation.
  Future<void> loadHome({bool refresh = false}) =>
      _loadFeed(YtmSection.home, refresh: refresh);

  /// One page of Explore; [refresh] replaces the shelves, otherwise appends the continuation.
  Future<void> loadExplore({bool refresh = false}) =>
      _loadFeed(YtmSection.explore, refresh: refresh);

  Future<void> _loadFeed(YtmSection section, {required bool refresh}) async {
    final YtmRemote<List<YtmShelf>> current = section == YtmSection.home
        ? state.home
        : state.explore;
    if (current.loading) {
      return;
    }
    if (!refresh && !current.hasMore) {
      return;
    }
    final String? continuation = refresh ? null : current.continuation;
    final int? epoch = _authEpoch;
    final int generation = _bumpSectionGeneration(section);
    _setFeed(section, current.copyWith(loading: true, clearError: true));
    try {
      final YtmFeed page = section == YtmSection.home
          ? await ref.read(bridgeProvider).ytmHome(continuation: continuation)
          : await ref
                .read(bridgeProvider)
                .ytmExplore(continuation: continuation);
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _sectionGeneration(section)) {
        return;
      }
      final List<YtmShelf> shelves = refresh
          ? mergeYtmShelves(const <YtmShelf>[], page.shelves)
          : mergeYtmShelves(current.value ?? const <YtmShelf>[], page.shelves);
      final String? returned = page.continuation;
      final String? nextContinuation =
          returned == null || returned.isEmpty || returned == continuation
          ? null
          : returned;
      _setFeed(
        section,
        YtmRemote<List<YtmShelf>>(
          value: shelves,
          continuation: nextContinuation,
        ),
      );
    } on Object catch (error) {
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _sectionGeneration(section)) {
        return;
      }
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (isCancelledYtmError(kind)) {
        _setFeed(section, current.copyWith(loading: false));
        return;
      }
      debugPrint('YtmFeedController.${section.name} failed: ${kind.name}');
      _setFeed(section, current.copyWith(loading: false, error: kind));
    }
  }

  void _setFeed(YtmSection section, YtmRemote<List<YtmShelf>> remote) {
    if (_disposed) {
      return;
    }
    state = section == YtmSection.home
        ? state.copyWith(home: remote)
        : state.copyWith(explore: remote);
  }

  /// Loads the signed-in library: liked songs plus saved playlists, albums and artists.
  Future<void> loadLibrary({bool refresh = true}) async {
    if (!_signedIn) {
      state = state.copyWith(library: const YtmRemote<YtmLibrary>());
      return;
    }
    final YtmRemote<YtmLibrary> current = state.library;
    if (current.loading) {
      return;
    }
    if (!refresh && current.value != null) {
      return;
    }
    final int? epoch = _authEpoch;
    final int generation = _bumpSectionGeneration(YtmSection.library);
    state = state.copyWith(
      library: current.copyWith(loading: true, clearError: true),
    );
    try {
      final YtmLibrary library = await ref.read(bridgeProvider).ytmLibrary();
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _sectionGeneration(YtmSection.library)) {
        return;
      }
      state = state.copyWith(library: YtmRemote<YtmLibrary>(value: library));
      ref
          .read(ytmDetailControllerProvider.notifier)
          .seedLikedVideoIds(
            library.likedSongs.map((YtmTrack track) => track.videoId),
          );
    } on Object catch (error) {
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _sectionGeneration(YtmSection.library)) {
        return;
      }
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (isCancelledYtmError(kind)) {
        state = state.copyWith(library: current.copyWith(loading: false));
        return;
      }
      debugPrint('YtmFeedController.library failed: ${kind.name}');
      state = state.copyWith(
        library: current.copyWith(loading: false, error: kind),
      );
    }
  }

  // ---- Search -----------------------------------------------------------------------------

  /// Applies new field text and schedules the debounced search (or clears on empty input).
  void setQuery(String raw) {
    if (raw == state.search.query) {
      return;
    }
    _searchDebounce?.cancel();
    _searchGeneration++;
    final YtmSearchState current = state.search;
    if (raw.trim().isEmpty) {
      state = state.copyWith(search: YtmSearchState(scope: current.scope));
      return;
    }
    state = state.copyWith(
      search: YtmSearchState(
        query: raw,
        submitted: raw.trim(),
        scope: current.scope,
        loading: true,
      ),
    );
    final int generation = _searchGeneration;
    _searchDebounce = Timer(searchDebounceDuration, () {
      if (_disposed || generation != _searchGeneration) {
        return;
      }
      unawaited(_runSearch(more: false, generation: generation));
    });
  }

  /// Searches the current query immediately (Enter in the field).
  void submitSearch() {
    _searchDebounce?.cancel();
    final YtmSearchState current = state.search;
    final String trimmed = current.query.trim();
    if (trimmed.isEmpty) {
      clearSearch();
      return;
    }
    _searchGeneration++;
    state = state.copyWith(
      search: YtmSearchState(
        query: current.query,
        submitted: trimmed,
        scope: current.scope,
        loading: true,
      ),
    );
    unawaited(_runSearch(more: false, generation: _searchGeneration));
  }

  /// Changes the filter chip; a live query re-runs immediately with the new scope.
  void setSearchScope(YtmSearchScope scope) {
    final YtmSearchState current = state.search;
    if (scope == current.scope) {
      return;
    }
    _searchDebounce?.cancel();
    _searchGeneration++;
    final String trimmed = current.query.trim();
    if (trimmed.isEmpty) {
      state = state.copyWith(search: current.copyWith(scope: scope));
      return;
    }
    state = state.copyWith(
      search: YtmSearchState(
        query: current.query,
        submitted: trimmed,
        scope: scope,
        loading: true,
      ),
    );
    unawaited(_runSearch(more: false, generation: _searchGeneration));
  }

  /// Clears the search field and returns to Home / Explore / Library.
  void clearSearch() {
    _searchDebounce?.cancel();
    _searchGeneration++;
    state = state.copyWith(search: YtmSearchState(scope: state.search.scope));
  }

  /// Retries the failed search page.
  void retrySearch() {
    final YtmSearchState current = state.search;
    if (current.submitted.isEmpty) {
      return;
    }
    _searchDebounce?.cancel();
    _searchGeneration++;
    state = state.copyWith(
      search: current.copyWith(
        loading: true,
        loadingMore: false,
        clearError: true,
      ),
    );
    unawaited(_runSearch(more: false, generation: _searchGeneration));
  }

  /// Loads the next page for every filter that reported a continuation.
  void loadMoreSearch() {
    final YtmSearchState current = state.search;
    if (current.loading || current.loadingMore || !current.hasMore) {
      return;
    }
    state = state.copyWith(
      search: current.copyWith(loadingMore: true, clearError: true),
    );
    unawaited(_runSearch(more: true, generation: _searchGeneration));
  }

  Future<void> _runSearch({required bool more, required int generation}) async {
    final YtmSearchState current = state.search;
    final String query = current.submitted;
    if (query.isEmpty) {
      return;
    }
    final YtmSearchScope scope = current.scope;
    final Map<YtmSearchFilter, String?> continuations = more
        ? current.continuations
        : const <YtmSearchFilter, String?>{};
    final List<YtmSearchFilter> filters = more
        ? scope.filters
              .where((YtmSearchFilter filter) {
                final String? token = continuations[filter];
                return token != null && token.isNotEmpty;
              })
              .toList(growable: false)
        : scope.filters;
    if (filters.isEmpty) {
      state = state.copyWith(
        search: current.copyWith(loading: false, loadingMore: false),
      );
      return;
    }
    final int? epoch = _authEpoch;
    final Bridge bridge = ref.read(bridgeProvider);
    final List<_SearchPage?> settled = List<_SearchPage?>.filled(filters.length, null);
    await Future.wait(<Future<void>>[
      for (int i = 0; i < filters.length; i++)
        bridge
            .ytmSearch(query: query, filter: filters[i], continuation: continuations[filters[i]])
            .then(
              (YtmSearchResults p) => _SearchPage(filter: filters[i], page: p),
              onError: (Object e) => _SearchPage(filter: filters[i], error: e),
            )
            .then((_SearchPage result) {
              settled[i] = result;
              if (_disposed || generation != _searchGeneration || epoch != _authEpoch ||
                  more || filters.length <= 1 || result.page == null) {
                return;
              }
              final List<YtmSearchResults> partial = <YtmSearchResults>[
                for (final _SearchPage? item in settled)
                  if (item?.page != null) item!.page!,
              ];
              if (partial.isNotEmpty) {
                final YtmSearchResults combined = combineSearchResults(partial);
                if (combined.tracks.isNotEmpty || combined.albums.isNotEmpty ||
                    combined.artists.isNotEmpty || combined.playlists.isNotEmpty) {
                  state = state.copyWith(
                    search: state.search.copyWith(results: combined, loading: false),
                  );
                }
              }
            }),
    ]);
    final List<_SearchPage> pages = settled.whereType<_SearchPage>().toList(growable: false);
    if (_disposed || generation != _searchGeneration || epoch != _authEpoch) {
      return;
    }
    final List<_SearchPage> failedPages = <_SearchPage>[
      for (final _SearchPage page in pages)
        if (page.error != null) page,
    ];
    final List<YtmErrorKind> failures = <YtmErrorKind>[];
    for (final _SearchPage result in failedPages) {
      final YtmErrorKind kind = ytmErrorKindOf(result.error!);
      if (!isCancelledYtmError(kind)) {
        failures.add(kind);
      }
    }
    final List<YtmSearchResults> success = <YtmSearchResults>[
      for (final _SearchPage result in pages)
        if (result.page != null) result.page!,
    ];
    if (success.isEmpty && failedPages.isNotEmpty && failures.isEmpty) {
      state = state.copyWith(
        search: current.copyWith(loading: false, loadingMore: false),
      );
      return;
    }
    final YtmSearchResults merged = combineSearchResults(<YtmSearchResults>[
      if (more && current.results != null) current.results!,
      ...success,
    ]);
    final bool authExpired = failures.contains(YtmErrorKind.authExpired);
    final bool resultsEmpty =
        merged.tracks.isEmpty &&
        merged.albums.isEmpty &&
        merged.artists.isEmpty &&
        merged.playlists.isEmpty;
    if (failures.isNotEmpty &&
        (authExpired || resultsEmpty || success.isEmpty)) {
      final YtmErrorKind kind = authExpired
          ? YtmErrorKind.authExpired
          : failures.first;
      debugPrint('YtmFeedController.search failed: ${kind.name}');
      state = state.copyWith(
        search: current.copyWith(
          loading: false,
          loadingMore: false,
          error: kind,
        ),
      );
      return;
    }
    final Map<YtmSearchFilter, String?> nextContinuations =
        <YtmSearchFilter, String?>{...continuations};
    for (final _SearchPage result in pages) {
      final YtmSearchResults? page = result.page;
      if (page == null) {
        continue;
      }
      final String? requested = continuations[result.filter];
      final String? token = page.continuation;
      if (token == null || token.isEmpty || token == requested) {
        nextContinuations.remove(result.filter);
      } else {
        nextContinuations[result.filter] = token;
      }
    }
    state = state.copyWith(
      search: YtmSearchState(
        query: state.search.query,
        submitted: query,
        scope: scope,
        results: merged,
        continuations: nextContinuations,
      ),
    );
  }
}

final class _SearchPage {
  const _SearchPage({required this.filter, this.page, this.error});

  final YtmSearchFilter filter;
  final YtmSearchResults? page;
  final Object? error;
}

/// The YouTube Music destination controller.
final NotifierProvider<YtmFeedController, YtmFeedState>
ytmFeedControllerProvider = NotifierProvider<YtmFeedController, YtmFeedState>(
  YtmFeedController.new,
  name: 'ytmFeed',
);
