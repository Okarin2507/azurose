/// The supporting pane's open state and selected tab (UX_SPEC §2.4, WP5.1).
///
/// The pane is shell state, not a route: `Q` toggles it on "Up next", `L` on
/// "Lyrics", and pressing the key for the tab already showing closes it. The
/// state is remembered for the session (the pane "remembers its tab and
/// open/closed state", §2.4); persisting it with the other UI state is
/// WP5.16d's `ui.` keys — no ad-hoc key is invented here.
library;

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Which tab the supporting pane shows.
enum SupportingPaneTab { upNext, lyrics }

extension SupportingPaneTabIndex on SupportingPaneTab {
  /// Index into the pane's `TabBar` / `TabBarView`.
  int get index => this == SupportingPaneTab.upNext ? 0 : 1;

  /// The tab for a `TabBar` index (0 is Up next; anything else is Lyrics).
  static SupportingPaneTab fromIndex(int index) =>
      index == 0 ? SupportingPaneTab.upNext : SupportingPaneTab.lyrics;
}

/// Whether the pane is open, and on which tab.
final class SupportingPaneState {
  const SupportingPaneState({
    this.isOpen = false,
    this.tab = SupportingPaneTab.upNext,
  });

  final bool isOpen;
  final SupportingPaneTab tab;

  SupportingPaneState copyWith({bool? isOpen, SupportingPaneTab? tab}) =>
      SupportingPaneState(isOpen: isOpen ?? this.isOpen, tab: tab ?? this.tab);

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is SupportingPaneState &&
          isOpen == other.isOpen &&
          tab == other.tab;

  @override
  int get hashCode => Object.hash(isOpen, tab);
}

/// Owns the pane's toggle semantics (§2.4 rule 3).
final class SupportingPaneController extends Notifier<SupportingPaneState> {
  @override
  SupportingPaneState build() => const SupportingPaneState();

  /// `Q` / `L`: open on [tab], or close when that tab is already showing.
  void toggle(SupportingPaneTab tab) {
    if (state.isOpen && state.tab == tab) {
      state = state.copyWith(isOpen: false);
    } else {
      state = SupportingPaneState(isOpen: true, tab: tab);
    }
  }

  /// Shows [tab] in the (already open) pane, e.g. from its `TabBar`.
  void select(SupportingPaneTab tab) {
    if (state.tab != tab) {
      state = state.copyWith(tab: tab);
    }
  }

  /// Closes the pane (its close button, `Esc`).
  void close() {
    if (state.isOpen) {
      state = state.copyWith(isOpen: false);
    }
  }
}

/// The supporting pane's state.
final NotifierProvider<SupportingPaneController, SupportingPaneState>
supportingPaneProvider =
    NotifierProvider<SupportingPaneController, SupportingPaneState>(
      SupportingPaneController.new,
      name: 'supportingPane',
    );
