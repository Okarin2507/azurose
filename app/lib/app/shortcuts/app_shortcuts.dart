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
/// player (WP5.3); the transport extras (volume, mute, shuffle, repeat),
/// `F5`, `Ctrl+Q`, `Ctrl+Z`, `Alt+1…3` and the O10 `?` sheet land with WP5.9.
/// `Ctrl+M` stays unbound until the mini-player window exists (owner question,
/// UX-D8); the sheet does not claim it. Handlers live in
/// `shortcut_handlers.dart`.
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
    SingleActivator(LogicalKeyboardKey.question): ShowShortcutsIntent(),
    // Esc closes one transient layer, never a destination (§2.3).
    SingleActivator(LogicalKeyboardKey.escape): CloseTopLayerIntent(),
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final PlayerController player = ref.read(playerControllerProvider);
    final ShortcutHandlers handlers = ShortcutHandlers(context, ref);

    // The tier-1 key only fires from the shell; the tier-2 chord works anywhere except in a
    // text field or below an open modal layer (UX_SPEC §9.1 rule 2, §9.4).
    bool transportEnabled(bool tier1) =>
        tier1 ? shellHasFocus() : notInTextField() && !modalLayerOpen();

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
          VolumeStepIntent: _GuardedAction<VolumeStepIntent>(
            enabled: (VolumeStepIntent intent) =>
                transportEnabled(intent.tier1),
            onInvoke: (VolumeStepIntent intent) {
              handlers.stepVolume(intent.direction);
              return null;
            },
          ),
          ToggleMuteIntent: _GuardedAction<ToggleMuteIntent>(
            enabled: (ToggleMuteIntent intent) => shellHasFocus(),
            onInvoke: (ToggleMuteIntent intent) {
              handlers.toggleMute();
              return null;
            },
          ),
          ToggleShuffleIntent: _GuardedAction<ToggleShuffleIntent>(
            enabled: (ToggleShuffleIntent intent) => transportEnabled(false),
            onInvoke: (ToggleShuffleIntent intent) {
              handlers.toggleShuffle();
              return null;
            },
          ),
          CycleRepeatIntent: _GuardedAction<CycleRepeatIntent>(
            enabled: (CycleRepeatIntent intent) => transportEnabled(false),
            onInvoke: (CycleRepeatIntent intent) {
              handlers.cycleRepeat();
              return null;
            },
          ),
          GoToLibraryTabIntent: _GuardedAction<GoToLibraryTabIntent>(
            enabled: (GoToLibraryTabIntent intent) =>
                notInTextField() && !modalLayerOpen(),
            onInvoke: (GoToLibraryTabIntent intent) {
              handlers.goToLibraryTab(intent.index);
              return null;
            },
          ),
          RescanLibraryIntent: _GuardedAction<RescanLibraryIntent>(
            enabled: (RescanLibraryIntent intent) =>
                notInTextField() && !modalLayerOpen(),
            onInvoke: (RescanLibraryIntent intent) {
              handlers.rescanLibrary();
              return null;
            },
          ),
          UndoIntent: _GuardedAction<UndoIntent>(
            enabled: (UndoIntent intent) => handlers.undoEnabled(),
            onInvoke: (UndoIntent intent) {
              handlers.undo();
              return null;
            },
          ),
          QuitIntent: _GuardedAction<QuitIntent>(
            onInvoke: (QuitIntent intent) {
              handlers.quit();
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
