/// The global keyboard map (UX_SPEC §9.2) and the actions behind it.
///
/// Tier 1 is the plain iced key; tier 2 is the chord that also works while a list has focus.
///
/// UX_SPEC §9.1 rule 1: the focused widget wins. A text field consumes editing keys, and a list,
/// grid or control consumes the keys it owns, so the plain-key transport (`Space`, arrows,
/// `Shift+arrow`) and `/` are disabled whenever primary focus is on an interactive widget — or a
/// modal dialog/menu/sheet is open above the page (WP5.3 review round 1, fix 2; see
/// `focus_guards.dart`). A disabled action makes `Shortcuts` ignore the key, which then falls
/// through to `DefaultTextEditingShortcuts` or the focused widget. The tier-2 transport chords
/// (`Ctrl+Space`, `Ctrl+←/→`, `Ctrl+Shift+←/→`) work from lists, grids and controls but stop at a
/// text field, where they move or select by word (UX_SPEC §9.1 rule 2). `Ctrl+F` always works.
///
/// `Q` / `L` toggle the supporting pane (WP5.1) and switch the matching
/// full-player tab while the player is open (§9.2); `F` toggles the full
/// player (WP5.3). `Ctrl+M` (mini-player window) and `?` (shortcuts sheet)
/// arrive with WP5.8/WP5.9. Handlers live in `shortcut_handlers.dart`.
library;

import 'dart:async';

import 'package:azurose/app/shortcuts/focus_guards.dart';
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
    // ? opens the one shortcuts sheet (O10, §9.2); a text field keeps its `?`.
    SingleActivator(LogicalKeyboardKey.question): ShowShortcutsIntent(),
    // Esc closes one transient layer, never a destination (§2.3).
    SingleActivator(LogicalKeyboardKey.escape): CloseTopLayerIntent(),
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final PlayerController player = ref.read(playerControllerProvider);
    final ShortcutHandlers handlers = ShortcutHandlers(context, ref);

    // The tier-1 key only fires from the shell; the tier-2 chord works anywhere except in a
    // text field (UX_SPEC §9.1 rule 2).
    bool transportEnabled(bool tier1) =>
        tier1 ? shellHasFocus() : notInTextField();

    return Shortcuts(
      shortcuts: bindings,
      child: Actions(
        actions: <Type, Action<Intent>>{
          TogglePlayPauseIntent: _GuardedAction<TogglePlayPauseIntent>(
            enabled: (TogglePlayPauseIntent intent) =>
                transportEnabled(intent.tier1),
            onInvoke: (TogglePlayPauseIntent intent) =>
                player.togglePlayPause().ignore(),
          ),
          NextTrackIntent: _GuardedAction<NextTrackIntent>(
            enabled: (NextTrackIntent intent) => transportEnabled(intent.tier1),
            onInvoke: (NextTrackIntent intent) => player.next().ignore(),
          ),
          PreviousTrackIntent: _GuardedAction<PreviousTrackIntent>(
            enabled: (PreviousTrackIntent intent) =>
                transportEnabled(intent.tier1),
            onInvoke: (PreviousTrackIntent intent) =>
                player.previous().ignore(),
          ),
          SeekIntent: _GuardedAction<SeekIntent>(
            enabled: (SeekIntent intent) => transportEnabled(intent.tier1),
            onInvoke: (SeekIntent intent) =>
                player.seekBy(intent.deltaS).ignore(),
          ),
          // Ctrl+F always works; `/` is tier 1 (I3).
          FocusSearchIntent: _GuardedAction<FocusSearchIntent>(
            onInvoke: (FocusSearchIntent intent) {
              handlers.focusSearch();
              return null;
            },
          ),
          SlashSearchIntent: _GuardedAction<SlashSearchIntent>(
            enabled: (SlashSearchIntent intent) => shellHasFocus(),
            onInvoke: (SlashSearchIntent intent) {
              handlers.focusSearch();
              return null;
            },
          ),
          GoToDestinationIntent: _GuardedAction<GoToDestinationIntent>(
            onInvoke: (GoToDestinationIntent intent) {
              handlers.goToDestination(intent.index);
              return null;
            },
          ),
          BackIntent: _GuardedAction<BackIntent>(
            onInvoke: (BackIntent intent) {
              handlers.back();
              return null;
            },
          ),
          TogglePaneIntent: _GuardedAction<TogglePaneIntent>(
            enabled: (TogglePaneIntent intent) => shellHasFocus(),
            onInvoke: (TogglePaneIntent intent) {
              handlers.togglePane(intent.tab);
              return null;
            },
          ),
          ToggleFullPlayerIntent: _GuardedAction<ToggleFullPlayerIntent>(
            enabled: (ToggleFullPlayerIntent intent) => shellHasFocus(),
            onInvoke: (ToggleFullPlayerIntent intent) {
              handlers.toggleFullPlayer();
              return null;
            },
          ),
          ShowShortcutsIntent: _GuardedAction<ShowShortcutsIntent>(
            enabled: (ShowShortcutsIntent intent) =>
                handlers.showShortcutsEnabled(),
            onInvoke: (ShowShortcutsIntent intent) {
              handlers.showShortcuts();
              return null;
            },
          ),
          CloseTopLayerIntent: _GuardedAction<CloseTopLayerIntent>(
            enabled: (CloseTopLayerIntent intent) =>
                handlers.closeTopLayerEnabled(),
            onInvoke: (CloseTopLayerIntent intent) {
              handlers.closeTopLayer();
              return null;
            },
          ),
        },
        child: child,
      ),
    );
  }
}

/// A `CallbackAction` that can be disabled, so `Shortcuts` falls through to the focused widget.
///
/// `CallbackAction` always reports itself enabled; overriding `isEnabled` is the documented way to
/// let a key reach the focused control or the outer default shortcuts (UX_SPEC §9.1 rule 1).
final class _GuardedAction<I extends Intent> extends Action<I> {
  _GuardedAction({required this.onInvoke, this.enabled});

  final Object? Function(I intent) onInvoke;
  final bool Function(I intent)? enabled;

  @override
  bool isEnabled(I intent) => enabled?.call(intent) ?? true;

  @override
  Object? invoke(I intent) => onInvoke(intent);
}
