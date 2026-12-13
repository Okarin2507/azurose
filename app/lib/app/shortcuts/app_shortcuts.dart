/// The global keyboard map (UX_SPEC §9.2) and the actions behind it.
///
/// Tier 1 is the plain iced key; tier 2 is the chord that also works while a list has focus.
/// Transport keys are ignored while a text field has focus, so typing never starts or skips
/// playback (UX_SPEC §9.1 rule 1). Single letters (`Q`, `L`, `F`, `?`) and the supporting pane
/// are P5; navigation, search, back and the transport are here.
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

/// Installs the P4 shortcut map above [child].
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
    // Search (UX_SPEC §2.5): the plain key is tier 1, the chord works everywhere.
    SingleActivator(LogicalKeyboardKey.slash): FocusSearchIntent(),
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

    return Shortcuts(
      shortcuts: bindings,
      child: Actions(
        actions: <Type, Action<Intent>>{
          TogglePlayPauseIntent: CallbackAction<TogglePlayPauseIntent>(
            onInvoke: (TogglePlayPauseIntent intent) {
              if (!_textFieldHasFocus()) {
                player.togglePlayPause().ignore();
              }
              return null;
            },
          ),
          NextTrackIntent: CallbackAction<NextTrackIntent>(
            onInvoke: (NextTrackIntent intent) {
              if (!_textFieldHasFocus()) {
                player.next().ignore();
              }
              return null;
            },
          ),
          PreviousTrackIntent: CallbackAction<PreviousTrackIntent>(
            onInvoke: (PreviousTrackIntent intent) {
              if (!_textFieldHasFocus()) {
                player.previous().ignore();
              }
              return null;
            },
          ),
          SeekIntent: CallbackAction<SeekIntent>(
            onInvoke: (SeekIntent intent) {
              if (!_textFieldHasFocus()) {
                player.seekBy(intent.deltaS).ignore();
              }
              return null;
            },
          ),
          FocusSearchIntent: CallbackAction<FocusSearchIntent>(
            onInvoke: (FocusSearchIntent intent) {
              router.go('/search');
              ref.read(searchFocusProvider.notifier).request();
              return null;
            },
          ),
          GoToDestinationIntent: CallbackAction<GoToDestinationIntent>(
            onInvoke: (GoToDestinationIntent intent) {
              router.go(destinationPaths[intent.index]);
              return null;
            },
          ),
          BackIntent: CallbackAction<BackIntent>(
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

/// UX_SPEC §9.1 rule 1: a text field consumes printable keys and arrows, so transport shortcuts
/// must not fire while one has focus.
bool _textFieldHasFocus() {
  final BuildContext? context = FocusManager.instance.primaryFocus?.context;
  if (context == null) {
    return false;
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
