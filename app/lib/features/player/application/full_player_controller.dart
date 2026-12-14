/// The full player's open state and last tab (WP5.3, UX_SPEC §4.7).
///
/// Shell state in spirit (the wide layer lives in the shell's content area,
/// §2.4/UX-D7; the Compact/Medium player is a route), but it lives in the
/// player feature because the layer and the route both render it — `app/`
/// imports it directly, like `player_controller.dart`, never the reverse
/// (§3.8 Dart rule 1). The selected tab is the *last used* one: the compact
/// player reopens on it (default Playing, UX-D21) and the wide layer on its
/// last Up next/Lyrics tab (default Up next, §4.7).
library;

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// A tab of the full player. The wide layer shows only [upNext] and
/// [lyrics] beside the cover (§4.7); [playing] and [audio] exist on
/// Compact/Medium (UX-D21).
enum FullPlayerTab { playing, upNext, lyrics, audio }

/// Index into the compact route's four-tab `TabBar` (Playing, Up next,
/// Lyrics, Audio). Explicit mapping, never `Enum.index` (review round 1).
int fullPlayerCompactIndex(FullPlayerTab tab) => switch (tab) {
  FullPlayerTab.playing => 0,
  FullPlayerTab.upNext => 1,
  FullPlayerTab.lyrics => 2,
  FullPlayerTab.audio => 3,
};

/// The tab for a compact `TabBar` index; anything else is [playing].
FullPlayerTab fullPlayerTabFromCompactIndex(int index) => switch (index) {
  1 => FullPlayerTab.upNext,
  2 => FullPlayerTab.lyrics,
  3 => FullPlayerTab.audio,
  _ => FullPlayerTab.playing,
};

/// Index into the wide layer's two-tab ("Up next | Lyrics") strip.
/// [playing] and [audio] have no wide tab and map to Up next.
int fullPlayerWideIndex(FullPlayerTab tab) =>
    tab == FullPlayerTab.lyrics ? 1 : 0;

/// The wide tab for [index] (0 is Up next; anything else is Lyrics).
FullPlayerTab fullPlayerTabFromWideIndex(int index) =>
    index == 1 ? FullPlayerTab.lyrics : FullPlayerTab.upNext;

/// The one "layer visible" predicate (WP5.3 review round 1): the layer
/// renders only on Expanded/Large windows, so every consumer — shell,
/// shortcuts, tests — must ask this, never `layerOpen` alone. A layer
/// left open while narrowed is hidden state, not a visible layer.
bool fullPlayerLayerVisible(FullPlayerState state, double windowWidth) =>
    state.layerOpen && windowWidth >= 840;

/// Whether the wide layer is open, and the full player's last tab.
final class FullPlayerState {
  const FullPlayerState({
    this.layerOpen = false,
    this.tab = FullPlayerTab.playing,
  });

  final bool layerOpen;
  final FullPlayerTab tab;

  FullPlayerState copyWith({bool? layerOpen, FullPlayerTab? tab}) =>
      FullPlayerState(
        layerOpen: layerOpen ?? this.layerOpen,
        tab: tab ?? this.tab,
      );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is FullPlayerState &&
          layerOpen == other.layerOpen &&
          tab == other.tab;

  @override
  int get hashCode => Object.hash(layerOpen, tab);
}

/// Owns the layer toggle and the last-tab memory (§4.7, §9.2 `F`/`Q`/`L`).
final class FullPlayerController extends Notifier<FullPlayerState> {
  @override
  FullPlayerState build() => const FullPlayerState();

  /// Selects [tab] (a tab tap, or `Q`/`L` inside the player). The wide
  /// layer reads it through the wide mapping, the compact route directly.
  void selectTab(FullPlayerTab tab) {
    if (state.tab != tab) {
      state = state.copyWith(tab: tab);
    }
  }

  /// Opens the wide layer, optionally switching to [tab] first.
  void openLayer({FullPlayerTab? tab}) {
    state = FullPlayerState(layerOpen: true, tab: tab ?? state.tab);
  }

  /// Closes the wide layer (its close button, `Esc`, `F`, back — §2.3/§9.2).
  void closeLayer() {
    if (state.layerOpen) {
      state = state.copyWith(layerOpen: false);
    }
  }

  /// `F` on a wide window: toggle the layer, keeping the last tab.
  void toggleLayer() {
    state = state.copyWith(layerOpen: !state.layerOpen);
  }
}

/// The full player's layer/tab state.
final NotifierProvider<FullPlayerController, FullPlayerState>
fullPlayerProvider = NotifierProvider<FullPlayerController, FullPlayerState>(
  FullPlayerController.new,
  name: 'fullPlayer',
);
