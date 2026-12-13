/// Focus requests for the search field, and the field-key classification
/// both field hosts share (WP5.12 round 1).
///
/// `Ctrl+F`, `/` and the rail destination all end up here: the shortcut navigates to Search and
/// bumps the counter, and the page focuses its field when the counter changes (UX_SPEC §2.5).
/// The compact page field and the title-bar field classify their keys with
/// [classifySearchFieldKey] so the two homes of one field (§2.5) can never
/// drift apart.
library;

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The shortcut label for moving into the results (§9.3), used by the
/// keyboard hint under the results. Enter / Shift+Enter come from the
/// catalogue definitions (`TrackActions`); there is no catalogue entry
/// for the bare ↓ key, so it is named once, here.
const String searchMoveDownShortcut = '↓';

/// Whether an IME composition is active in [value]: while it is, Enter
/// confirms the composition and Escape cancels it, so neither may reach
/// the search (round-1 important: Japanese/Vietnamese input).
bool searchFieldIsComposing(TextEditingValue value) =>
    value.composing.isValid && !value.composing.isCollapsed;

/// What a search-field key press should do (UX_SPEC §9.3).
enum SearchFieldKeyAction { ignore, moveIntoResults, escape, activateTopHit }

/// Classifies one field key press. Pure so the IME and modifier guards are
/// unit-tested once for both field hosts:
///
/// - while composing, every key is ignored (the IME owns Enter/Esc);
/// - ↓ moves into the results only unmodified (Shift+↓ and friends are
///   text-editing keys and stay with the field);
/// - Escape acts only unmodified (the caller decides clear vs leave by
///   whether the query is already empty: first Esc clears, Esc on an
///   empty field leaves — coordinator decision, round 1);
/// - Enter always activates (the caller picks play / queue / play-next
///   from the modifiers).
SearchFieldKeyAction classifySearchFieldKey({
  required LogicalKeyboardKey key,
  required bool shift,
  required bool control,
  required bool alt,
  required bool composing,
}) {
  if (composing) {
    return SearchFieldKeyAction.ignore;
  }
  final bool modified = shift || control || alt;
  if (key == LogicalKeyboardKey.arrowDown) {
    return modified
        ? SearchFieldKeyAction.ignore
        : SearchFieldKeyAction.moveIntoResults;
  }
  if (key == LogicalKeyboardKey.escape) {
    return modified ? SearchFieldKeyAction.ignore : SearchFieldKeyAction.escape;
  }
  if (key == LogicalKeyboardKey.enter ||
      key == LogicalKeyboardKey.numpadEnter) {
    return SearchFieldKeyAction.activateTopHit;
  }
  return SearchFieldKeyAction.ignore;
}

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
