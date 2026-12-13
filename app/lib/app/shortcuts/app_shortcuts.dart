/// The global keyboard map (UX_SPEC §9.2) and the actions behind it.
///
/// Tier 1 is the plain iced key; tier 2 is the chord that also works while a list has focus.
/// Transport keys and the tier-1 `/` are disabled while a text field has focus, so typing never
/// starts or skips playback and never opens Search (UX_SPEC §9.1 rule 1). The actions carry that
/// gate through `Action.isEnabled`: a disabled action makes `Shortcuts` ignore the key, which then
/// falls through to `DefaultTextEditingShortcuts` and the focused field, exactly as rule 1 says.
/// Single letters (`Q`, `L`, `F`, `?`) and the supporting pane are P5; navigation, search, back and
/// the transport are here.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/app/shortcuts/shortcut_intents.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/search/application/search_focus.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// Installs the P4 shortcut map. It must sit below `WidgetsApp` (the app's `MaterialApp.builder`
/// does that) so its bindings are nearer to the focus than `WidgetsApp.defaultShortcuts`.
class AppShortcuts extends ConsumerWidget {
  const AppShortcuts({required this.child, super.key});

  final Widget child;

  /// One activator per UX_SPEC §9.2 row. `SingleActivator` matches the focused-keyboard state.
  static const Map<ShortcutActivator, Intent>
  bindings = <ShortcutActivator, Intent>{
    // Transport, tier 1 and tier 2 (UX_SPEC §9.1).
    SingleActivator(LogicalKeyboardKey.space): TogglePlayPauseIntent(),
    SingleActivator(LogicalKeyboardKey.space, control: true):
        TogglePlayPauseIntent(),
    SingleActivator(LogicalKeyboardKey.arrowRight): NextTrackIntent(),
    SingleActivator(LogicalKeyboardKey.arrowRight, control: true):
        NextTrackIntent(),
    SingleActivator(LogicalKeyboardKey.arrowLeft): PreviousTrackIntent(),
    SingleActivator(LogicalKeyboardKey.arrowLeft, control: true):
        PreviousTrackIntent(),
    SingleActivator(LogicalKeyboardKey.arrowRight, shift: true): SeekIntent(
      PlayerController.seekStepS,
    ),
    SingleActivator(LogicalKeyboardKey.arrowRight, control: true, shift: true):
        SeekIntent(PlayerController.seekStepS),
    SingleActivator(LogicalKeyboardKey.arrowLeft, shift: true): SeekIntent(
      -PlayerController.seekStepS,
    ),
    SingleActivator(LogicalKeyboardKey.arrowLeft, control: true, shift: true):
        SeekIntent(-PlayerController.seekStepS),
    // Search (UX_SPEC §2.5): `/` is tier 1 and never fires in a text field; Ctrl+F always works.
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
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final PlayerController player = ref.read(playerControllerProvider);
    final GoRouter router = ref.watch(routerProvider);

    void focusSearch() {
      router.go('/search');
      ref.read(searchFocusProvider.notifier).request();
    }

    return Shortcuts(
      shortcuts: bindings,
      child: Actions(
        actions: <Type, Action<Intent>>{
          // Transport works from the shell; a text field keeps its own keys.
          TogglePlayPauseIntent: _GuardedAction<TogglePlayPauseIntent>(
            enabled: _notInTextField,
            onInvoke: (TogglePlayPauseIntent intent) =>
                player.togglePlayPause().ignore(),
          ),
          NextTrackIntent: _GuardedAction<NextTrackIntent>(
            enabled: _notInTextField,
            onInvoke: (NextTrackIntent intent) => player.next().ignore(),
          ),
          PreviousTrackIntent: _GuardedAction<PreviousTrackIntent>(
            enabled: _notInTextField,
            onInvoke: (PreviousTrackIntent intent) =>
                player.previous().ignore(),
          ),
          SeekIntent: _GuardedAction<SeekIntent>(
            enabled: _notInTextField,
            onInvoke: (SeekIntent intent) =>
                player.seekBy(intent.deltaS).ignore(),
          ),
          // Ctrl+F always works; `/` is tier 1 and must not be eaten while typing (I3).
          FocusSearchIntent: _GuardedAction<FocusSearchIntent>(
            onInvoke: (FocusSearchIntent intent) => focusSearch(),
          ),
          SlashSearchIntent: _GuardedAction<SlashSearchIntent>(
            enabled: _notInTextField,
            onInvoke: (SlashSearchIntent intent) => focusSearch(),
          ),
          GoToDestinationIntent: _GuardedAction<GoToDestinationIntent>(
            onInvoke: (GoToDestinationIntent intent) =>
                router.go(destinationPaths[intent.index]),
          ),
          BackIntent: _GuardedAction<BackIntent>(
            onInvoke: (BackIntent intent) {
              // UX_SPEC §2.3: close the top layer first (P5), then pop a detail route,
              // then go to Library, then nothing on desktop.
              if (router.canPop()) {
                router.pop();
              } else if (router.routerDelegate.currentConfiguration.uri.path !=
                  '/library') {
                router.go('/library');
              }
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
/// let a key reach `DefaultTextEditingShortcuts` and the text field beneath (UX_SPEC §9.1 rule 1).
final class _GuardedAction<I extends Intent> extends Action<I> {
  _GuardedAction({required this.onInvoke, this.enabled});

  final Object? Function(I intent) onInvoke;
  final bool Function()? enabled;

  @override
  bool isEnabled(I intent) => enabled?.call() ?? true;

  @override
  Object? invoke(I intent) => onInvoke(intent);
}

/// UX_SPEC §9.1 rule 1: a text field consumes printable keys and arrows, so the shell's shortcuts
/// must not fire while one has focus.
bool _notInTextField() => !_textFieldHasFocus();

bool _textFieldHasFocus() {
  final BuildContext? context = FocusManager.instance.primaryFocus?.context;
  if (context == null) {
    return false;
  }
  if (context.widget is EditableText) {
    return true;
  }
  bool inTextField = false;
  context.visitAncestorElements((Element element) {
    if (element.widget is EditableText) {
      inTextField = true;
      return false;
    }
    return true;
  });
  return inTextField;
}
