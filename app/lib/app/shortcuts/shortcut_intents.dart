/// The intents behind the global keyboard map (UX_SPEC §9.2).
///
/// Kept in `app/shortcuts/` so `Shortcuts` and `Actions` agree on one vocabulary, and a future
/// `?` sheet can enumerate them from the action catalogue (`core/actions/`).
library;

import 'package:flutter/widgets.dart';

/// Space / Ctrl+Space (`Transport::TogglePlayPause`).
class TogglePlayPauseIntent extends Intent {
  const TogglePlayPauseIntent();
}

/// → / Ctrl+→ (`Transport::Next`).
class NextTrackIntent extends Intent {
  const NextTrackIntent();
}

/// ← / Ctrl+← (`Transport::Previous`).
class PreviousTrackIntent extends Intent {
  const PreviousTrackIntent();
}

/// Shift+→ / Shift+← and their tier-2 chords (`Transport::SeekSeconds`).
class SeekIntent extends Intent {
  const SeekIntent(this.deltaS);

  /// Seconds to add to the current position; negative seeks backwards.
  final double deltaS;
}

/// Ctrl+F: navigate to Search and focus its field, from anywhere (UX_SPEC §2.5, §9.1).
///
/// The plain `/` has its own [SlashSearchIntent] because it is tier 1 and must not fire while a
/// text field has focus.
class FocusSearchIntent extends Intent {
  const FocusSearchIntent();
}

/// The tier-1 `/` only: ignored while a text field has focus (UX_SPEC §9.1 rule 3).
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
