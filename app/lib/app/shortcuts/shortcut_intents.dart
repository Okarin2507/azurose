/// The intents behind the global keyboard map (UX_SPEC §9.2).
///
/// Kept in `app/shortcuts/` so `Shortcuts` and `Actions` agree on one vocabulary, and a future
/// `?` sheet can enumerate them from the action catalogue (`core/actions/`).
///
/// Transport intents carry [tier1]: the plain iced key is tier 1 and only fires while focus is on
/// the shell; the Ctrl chord is tier 2 and works everywhere except in a text field (UX_SPEC §9.1).
library;

import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:flutter/widgets.dart';

/// Space / Ctrl+Space (`Transport::TogglePlayPause`).
class TogglePlayPauseIntent extends Intent {
  const TogglePlayPauseIntent({this.tier1 = false});

  /// True for the plain `Space` (tier 1), false for `Ctrl+Space` (tier 2).
  final bool tier1;
}

/// → / Ctrl+→ (`Transport::Next`).
class NextTrackIntent extends Intent {
  const NextTrackIntent({this.tier1 = false});

  /// True for the plain `→` (tier 1), false for `Ctrl+→` (tier 2).
  final bool tier1;
}

/// ← / Ctrl+← (`Transport::Previous`).
class PreviousTrackIntent extends Intent {
  const PreviousTrackIntent({this.tier1 = false});

  /// True for the plain `←` (tier 1), false for `Ctrl+←` (tier 2).
  final bool tier1;
}

/// Shift+→ / Shift+← and their tier-2 chords (`Transport::SeekSeconds`).
class SeekIntent extends Intent {
  const SeekIntent(this.deltaS, {this.tier1 = false});

  /// Seconds to add to the current position; negative seeks backwards.
  final double deltaS;

  /// True for the plain `Shift+arrow` (tier 1), false for the `Ctrl+Shift` chord (tier 2).
  final bool tier1;
}

/// Ctrl+F: navigate to Search and focus its field, from anywhere (UX_SPEC §2.5, §9.1).
///
/// The plain `/` has its own [SlashSearchIntent] because it is tier 1 and must not fire while a
/// focused widget owns the key.
class FocusSearchIntent extends Intent {
  const FocusSearchIntent();
}

/// The tier-1 `/` only: ignored while a control, list item, grid item or text field has focus.
class SlashSearchIntent extends Intent {
  const SlashSearchIntent();
}

/// Ctrl+1 … Ctrl+5: go to a top-level destination (UX_SPEC §9.2).
class GoToDestinationIntent extends Intent {
  const GoToDestinationIntent(this.index);

  /// Index into `destinationPaths`.
  final int index;
}

/// Alt+←: the one back rule (UX_SPEC §2.3, steps 2–4).
class BackIntent extends Intent {
  const BackIntent();
}

/// Q / L (tier 1): toggle the supporting pane on [tab] (UX_SPEC §2.4, §9.2).
class TogglePaneIntent extends Intent {
  const TogglePaneIntent(this.tab);

  final SupportingPaneTab tab;
}

/// F (tier 1): toggle the full player — the wide layer on wide windows,
/// the route below them (UX_SPEC §4.7, §9.2, WP5.3).
class ToggleFullPlayerIntent extends Intent {
  const ToggleFullPlayerIntent();
}

/// Esc (tier 1): close the top-most transient layer — the supporting pane,
/// then the full-player route — and never switch destination (§2.3).
class CloseTopLayerIntent extends Intent {
  const CloseTopLayerIntent();
}

/// `?` (tier 1): open the O10 keyboard shortcuts sheet (UX_SPEC §9.2).
class ShowShortcutsIntent extends Intent {
  const ShowShortcutsIntent();
}
