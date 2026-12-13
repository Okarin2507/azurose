/// Focus requests for the search field.
///
/// `Ctrl+F`, `/` and the rail destination all end up here: the shortcut navigates to Search and
/// bumps the counter, and the page focuses its field when the counter changes (UX_SPEC §2.5).
library;

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Increments for every request to focus the search field.
final class SearchFocusController extends Notifier<int> {
  @override
  int build() => 0;

  /// Asks the search page to focus its field. Safe when the page is not built yet: navigating
  /// rebuilds it with `autofocus`.
  void request() => state = state + 1;
}

/// The search-focus request counter.
final NotifierProvider<SearchFocusController, int> searchFocusProvider =
    NotifierProvider<SearchFocusController, int>(
      SearchFocusController.new,
      name: 'searchFocus',
    );

/// Increments for every request to move focus into the results (↓ in the
/// field, UX_SPEC §9.3). The title-bar field cannot reach the page's rows
/// (import direction forbids it), so it bumps this counter instead and the
/// Search page focuses its first visible row.
final class SearchResultsFocusController extends Notifier<int> {
  @override
  int build() => 0;

  /// Asks the Search page to focus its first visible result row.
  void request() => state = state + 1;
}

/// The results-focus request counter.
final NotifierProvider<SearchResultsFocusController, int>
searchResultsFocusProvider =
    NotifierProvider<SearchResultsFocusController, int>(
      SearchResultsFocusController.new,
      name: 'searchResultsFocus',
    );
