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
