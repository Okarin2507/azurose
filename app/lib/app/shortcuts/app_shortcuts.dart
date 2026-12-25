/// The global keyboard map (UX_SPEC §9.2) and the actions behind it.
///
/// Tier 1 is the plain iced key; tier 2 is the chord that also works while a list has focus.
///
/// UX_SPEC §9.1 rule 1: the focused widget wins. A text field consumes editing keys, and a list,
/// grid or control consumes the keys it owns, so the plain-key transport (`Space`, arrows,
/// `Shift+arrow`) and `/` are disabled whenever primary focus is on an interactive widget — or a
/// modal dialog/menu/sheet is open above the page (WP5.3 review round 1, fix 2; see
/// `core/actions/focus_guards.dart`). A disabled action makes `Shortcuts` ignore the key, which then falls
/// through to `DefaultTextEditingShortcuts` or the focused widget. The tier-2 transport chords
/// (`Ctrl+Space`, `Ctrl+←/→`, `Ctrl+Shift+←/→`) work from lists, grids and controls but stop at a
/// text field, where they move or select by word (UX_SPEC §9.1 rule 2). `Ctrl+F` always works.
///
/// `Q` / `L` toggle the supporting pane (WP5.1) and switch the matching
/// full-player tab while the player is open (§9.2); `F` toggles the full
/// player (WP5.3); the transport extras (volume, mute, shuffle, repeat),
/// `F5`, `Ctrl+Q`, `Ctrl+Z`, `Alt+1…3` and the O10 `?` sheet land with WP5.9.
/// `Ctrl+P` / `Ctrl+L` / `Ctrl+E` act on the focused catalogue item; when no
/// item consumes the chord they fall back to the current track (§9.3,
/// WP5.15b). `Ctrl+M` toggles the desktop mini-player mode (WP5.20b, D-30);
/// handlers live in `shortcut_handlers.dart`.
library;

import 'package:azurose/app/shortcuts/shortcut_actions.dart';
import 'package:azurose/app/shortcuts/shortcut_handlers.dart';
import 'package:azurose/app/shortcuts/shortcut_intents.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Installs the P4 shortcut map. It must sit below `WidgetsApp` (the app's `MaterialApp.builder`
/// does that) so its bindings are nearer to the focus than `WidgetsApp.defaultShortcuts`.
class AppShortcuts extends ConsumerWidget {
  const AppShortcuts({required this.child, super.key});

  final Widget child;

  /// One activator per UX_SPEC §9.2 row. `SingleActivator` matches the focused-keyboard state.
  static const Map<ShortcutActivator, Intent>
  bindings = <ShortcutActivator, Intent>{
    // Transport, tier 1 (plain, only on the shell) and tier 2 (chord, everywhere except in a
    // text field).
    SingleActivator(LogicalKeyboardKey.space): TogglePlayPauseIntent(
      tier1: true,
    ),
    SingleActivator(LogicalKeyboardKey.space, control: true):
        TogglePlayPauseIntent(),
    SingleActivator(LogicalKeyboardKey.arrowRight): NextTrackIntent(
      tier1: true,
    ),
    SingleActivator(LogicalKeyboardKey.arrowRight, control: true):
        NextTrackIntent(),
    SingleActivator(LogicalKeyboardKey.arrowLeft): PreviousTrackIntent(
      tier1: true,
    ),
    SingleActivator(LogicalKeyboardKey.arrowLeft, control: true):
        PreviousTrackIntent(),
    SingleActivator(LogicalKeyboardKey.arrowRight, shift: true): SeekIntent(
      PlayerController.seekStepS,
      tier1: true,
    ),
    SingleActivator(LogicalKeyboardKey.arrowRight, control: true, shift: true):
        SeekIntent(PlayerController.seekStepS),
    SingleActivator(LogicalKeyboardKey.arrowLeft, shift: true): SeekIntent(
      -PlayerController.seekStepS,
      tier1: true,
    ),
    SingleActivator(LogicalKeyboardKey.arrowLeft, control: true, shift: true):
        SeekIntent(-PlayerController.seekStepS),
    // Search (UX_SPEC §2.5): `/` is tier 1 and never fires over a focused widget; Ctrl+F always
    // works, including from a text field.
    SingleActivator(LogicalKeyboardKey.slash): SlashSearchIntent(),
    SingleActivator(LogicalKeyboardKey.keyF, control: true):
        FocusSearchIntent(),
    // Destinations (UX_SPEC §9.2); Ctrl+, also opens Settings.
    SingleActivator(LogicalKeyboardKey.digit1, control: true):
        GoToDestinationIntent(0),
    SingleActivator(LogicalKeyboardKey.digit2, control: true):
        GoToDestinationIntent(1),
    SingleActivator(LogicalKeyboardKey.digit3, control: true):
        GoToDestinationIntent(2),
    SingleActivator(LogicalKeyboardKey.digit4, control: true):
        GoToDestinationIntent(3),
    SingleActivator(LogicalKeyboardKey.digit5, control: true):
        GoToDestinationIntent(4),
    SingleActivator(LogicalKeyboardKey.comma, control: true):
        GoToDestinationIntent(4),
    // Back (UX_SPEC §2.3).
    SingleActivator(LogicalKeyboardKey.arrowLeft, alt: true): BackIntent(),
    // Supporting pane (UX_SPEC §2.4, §9.2): tier 1, shell focus only.
    SingleActivator(LogicalKeyboardKey.keyQ): TogglePaneIntent(
      SupportingPaneTab.upNext,
    ),
    SingleActivator(LogicalKeyboardKey.keyL): TogglePaneIntent(
      SupportingPaneTab.lyrics,
    ),
    // F toggles the full player (tier 1, shell focus only; §9.2).
    SingleActivator(LogicalKeyboardKey.keyF): ToggleFullPlayerIntent(),
    // T toggles the Lyrics & Queue panel in Music Video mode (Cinema mode).
    SingleActivator(LogicalKeyboardKey.keyT): ToggleVideoPanelIntent(),
    // Volume and mute (§9.2): ↑/↓ and K/J are tier 1, the Ctrl chords are tier 2.
    SingleActivator(LogicalKeyboardKey.arrowUp): VolumeStepIntent(
      1,
      tier1: true,
    ),
    SingleActivator(LogicalKeyboardKey.arrowUp, control: true):
        VolumeStepIntent(1),
    SingleActivator(LogicalKeyboardKey.arrowDown): VolumeStepIntent(
      -1,
      tier1: true,
    ),
    SingleActivator(LogicalKeyboardKey.arrowDown, control: true):
        VolumeStepIntent(-1),
    SingleActivator(LogicalKeyboardKey.keyK): VolumeStepIntent(1, tier1: true),
    SingleActivator(LogicalKeyboardKey.keyJ): VolumeStepIntent(-1, tier1: true),
    SingleActivator(LogicalKeyboardKey.keyM): ToggleMuteIntent(),
    // Mini-player window (UX_SPEC §2.4 item 6, §9.2, D-30): a desktop chord,
    // like Ctrl+Q available below transient layers.
    SingleActivator(LogicalKeyboardKey.keyM, control: true):
        ToggleMiniPlayerIntent(),
    // Shuffle and repeat (§9.2) are chords, so they also work from a list.
    SingleActivator(LogicalKeyboardKey.keyS, control: true):
        ToggleShuffleIntent(),
    SingleActivator(LogicalKeyboardKey.keyR, control: true):
        CycleRepeatIntent(),
    // Library tabs (§9.2): Alt+1…3 only act while Library is the current destination.
    SingleActivator(LogicalKeyboardKey.digit1, alt: true): GoToLibraryTabIntent(
      0,
    ),
    SingleActivator(LogicalKeyboardKey.digit2, alt: true): GoToLibraryTabIntent(
      1,
    ),
    SingleActivator(LogicalKeyboardKey.digit3, alt: true): GoToLibraryTabIntent(
      2,
    ),
    // Rescan (§9.2): F5 never fires over a text field or an open modal layer.
    SingleActivator(LogicalKeyboardKey.f5): RescanLibraryIntent(),
    // Undo while the engine's single slot is live (§9.2).
    SingleActivator(LogicalKeyboardKey.keyZ, control: true): UndoIntent(),
    // Ctrl+Q always initiates the clean quit, even below a layer (legacy parity).
    SingleActivator(LogicalKeyboardKey.keyQ, control: true): QuitIntent(),
    // ? opens the one shortcuts sheet (O10, §9.2); a text field keeps its `?`.
    // The character activator matches Shift+/ on layouts where `?` is Shift+/.
    CharacterActivator('?'): ShowShortcutsIntent(),
    // Esc closes one transient layer, never a destination (§2.3).
    SingleActivator(LogicalKeyboardKey.escape): CloseTopLayerIntent(),
    // Catalogue chords (§9.3) fall back to the current track when no focused
    // row or card consumes them; the focused item sits deeper in the focus
    // chain and handles the key first (WP5.15b).
    SingleActivator(LogicalKeyboardKey.keyP, control: true):
        CatalogueAddToPlaylistIntent(),
    SingleActivator(LogicalKeyboardKey.keyL, control: true):
        CatalogueToggleFavoriteIntent(),
    SingleActivator(LogicalKeyboardKey.keyE, control: true):
        CatalogueEditTagsIntent(),
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ShortcutHandlers handlers = ShortcutHandlers(context, ref);
    return Shortcuts(
      shortcuts: bindings,
      child: Actions(
        actions: buildShortcutActions(ref, handlers),
        child: child,
      ),
    );
  }
}
