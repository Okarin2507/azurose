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
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:azurose/features/search/application/search_state_notifier.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

export 'package:azurose/features/search/application/search_state_notifier.dart';

/// Holds the query, the debounced bridge search, the type filter, the
/// expanded groups and the recent searches.
final class GlobalSearchController extends Notifier<SearchState> {
  /// The UI-state key of the recent searches (GAP-U1, §6.6).
  static const String recentsKey = 'ui.search.recents';

  /// At most this many recent searches are kept (§4.5: up to 10).
  static const int maxRecents = 10;

  /// Type-ahead debounce; a test may shorten it on the notifier instance.
  Duration debounceDuration = const Duration(milliseconds: 200);

  /// How long a search may pend before the progress line shows (§8.1).
  Duration progressAfter = const Duration(milliseconds: 300);

  /// The current query generation (bumped on every text change); the
  /// activation path compares it across an awaited immediate search so
  /// Enter can never act on a superseded query (round-1 blocker).
  int get queryGeneration => _generation;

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
    // A collections change does the same for playlist hits (round 1,
    // important): a deleted or renamed playlist must leave the results.
    void rerun(int next) {
      if (next == 0 || state.isIdle || state.pending) {
        return;
      }
      unawaited(retry());
    }

    ref.listen<int>(
      libraryGenerationProvider,
      (int? previous, int next) => rerun(next),
    );
    ref.listen<int>(
      collectionsGenerationProvider,
      (int? previous, int next) => rerun(next),
    );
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

  /// Cancels any pending debounce and searches the current query now.
  /// Enter-in-field activation uses this so it never acts on an earlier
  /// query's results while a newer query is still debouncing (round-1
  /// blocker); the caller re-checks [queryGeneration] after the await.
  Future<void> searchNow() async {
    _debounce?.cancel();
    if (!state.pending) {
      state = state.copyWith(pending: true, failed: false);
    }
    await _runSearch();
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
        resultsQuery: query,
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
