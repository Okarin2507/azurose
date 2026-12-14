/// The global keyboard map (UX_SPEC §9.2) and the actions behind it.
///
/// Tier 1 is the plain iced key; tier 2 is the chord that also works while a list has focus.
///
/// UX_SPEC §9.1 rule 1: the focused widget wins. A text field consumes editing keys, and a list,
/// grid or control consumes the keys it owns, so the plain-key transport (`Space`, arrows,
/// `Shift+arrow`) and `/` are disabled whenever primary focus is on an interactive widget. A
/// disabled action makes `Shortcuts` ignore the key, which then falls through to
/// `DefaultTextEditingShortcuts` or the focused widget. The tier-2 transport chords (`Ctrl+Space`,
/// `Ctrl+←/→`, `Ctrl+Shift+←/→`) work from lists, grids and controls but stop at a text field, where
/// they move or select by word (UX_SPEC §9.1 rule 2). `Ctrl+F` always works.
///
/// `Q` / `L` toggle the supporting pane (WP5.1) and switch the matching
/// full-player tab while the player is open (§9.2); `F` toggles the full
/// player (WP5.3). `Ctrl+M` (mini-player window) and `?` (shortcuts sheet)
/// arrive with WP5.8/WP5.9.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/app/shortcuts/shortcut_intents.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart'
    show InkResponse, Scaffold, ScaffoldState;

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
    // Esc closes one transient layer, never a destination (§2.3).
    SingleActivator(LogicalKeyboardKey.escape): CloseTopLayerIntent(),
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final PlayerController player = ref.read(playerControllerProvider);
    final GoRouter router = ref.watch(routerProvider);

    void focusSearch() {
      router.go('/search');
      // §2.5 (review WP5.1 I4): medium/wide desktop has exactly one search
      // field — the title bar's. Compact/touch uses the Search page's field
      // (the counter the page listens to).
      final bool titleField =
          MediaQuery.sizeOf(context).width >= 600 &&
          ref.read(capabilitiesProvider).isDesktop;
      if (titleField) {
        // Two frames out: the navigation mounts the new route (and its
        // focus scope, which autofocuses on mount) this frame; focusing
        // immediately — or even one post-frame — loses to the scope. The
        // nested callback lands after the scope's own focus move. The node
        // is captured now (not via ref inside the callback, which may run
        // after this widget unmounted) and re-checked for attachment.
        final FocusNode titleNode = ref.read(titleSearchFocusProvider);
        WidgetsBinding.instance.addPostFrameCallback((_) {
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (context.mounted &&
                (titleNode.context?.mounted ?? false) &&
                titleNode.enclosingScope != null) {
              titleNode.requestFocus();
            }
          });
        });
      } else {
        ref.read(searchFocusProvider.notifier).request();
      }
    }

    Object? togglePane(SupportingPaneTab tab) {
      // Wide windows toggle the pane; medium/compact open the full player,
      // whose tabs hold the same Up next / Lyrics (§2.2). Inside the full
      // player (layer or route) Q/L select the matching tab (§9.2).
      final FullPlayerTab playerTab = tab == SupportingPaneTab.lyrics
          ? FullPlayerTab.lyrics
          : FullPlayerTab.upNext;
      if (MediaQuery.sizeOf(context).width >= 840) {
        if (ref.read(fullPlayerProvider).layerOpen) {
          ref.read(fullPlayerProvider.notifier).selectTab(playerTab);
        } else {
          ref.read(supportingPaneProvider.notifier).toggle(tab);
        }
      } else {
        ref.read(fullPlayerProvider.notifier).selectTab(playerTab);
        router.go(PlayerRoutes.fullPlayer);
      }
      return null;
    }

    Object? toggleFullPlayer() {
      // F (§9.2): the wide layer toggles on wide windows (UX-D7); below
      // them the route toggles (close it when already on it).
      if (MediaQuery.sizeOf(context).width >= 840) {
        ref.read(fullPlayerProvider.notifier).toggleLayer();
      } else if (router.routerDelegate.currentConfiguration.uri.path ==
          PlayerRoutes.fullPlayer) {
        if (router.canPop()) {
          router.pop();
        } else {
          router.go('/library');
        }
      } else {
        router.go(PlayerRoutes.fullPlayer);
      }
      return null;
    }

    return Shortcuts(
      shortcuts: bindings,
      child: Actions(
        actions: <Type, Action<Intent>>{
          // The tier-1 key only fires from the shell; the tier-2 chord works anywhere except in a
          // text field (UX_SPEC §9.1 rule 2).
          TogglePlayPauseIntent: _GuardedAction<TogglePlayPauseIntent>(
            enabled: (TogglePlayPauseIntent intent) =>
                intent.tier1 ? _shellFocus() : _notInTextField(),
            onInvoke: (TogglePlayPauseIntent intent) =>
                player.togglePlayPause().ignore(),
          ),
          NextTrackIntent: _GuardedAction<NextTrackIntent>(
            enabled: (NextTrackIntent intent) =>
                intent.tier1 ? _shellFocus() : _notInTextField(),
            onInvoke: (NextTrackIntent intent) => player.next().ignore(),
          ),
          PreviousTrackIntent: _GuardedAction<PreviousTrackIntent>(
            enabled: (PreviousTrackIntent intent) =>
                intent.tier1 ? _shellFocus() : _notInTextField(),
            onInvoke: (PreviousTrackIntent intent) =>
                player.previous().ignore(),
          ),
          SeekIntent: _GuardedAction<SeekIntent>(
            // Tier 1 is shell-only; the Ctrl+Shift chord would otherwise steal word selection
            // in a text field, so it stops there (UX_SPEC §9.1 rule 2).
            enabled: (SeekIntent intent) =>
                intent.tier1 ? _shellFocus() : _notInTextField(),
            onInvoke: (SeekIntent intent) =>
                player.seekBy(intent.deltaS).ignore(),
          ),
          // Ctrl+F always works; `/` is tier 1 (I3).
          FocusSearchIntent: _GuardedAction<FocusSearchIntent>(
            onInvoke: (FocusSearchIntent intent) => focusSearch(),
          ),
          SlashSearchIntent: _GuardedAction<SlashSearchIntent>(
            enabled: (SlashSearchIntent intent) => _shellFocus(),
            onInvoke: (SlashSearchIntent intent) => focusSearch(),
          ),
          GoToDestinationIntent: _GuardedAction<GoToDestinationIntent>(
            onInvoke: (GoToDestinationIntent intent) =>
                router.go(destinationPaths[intent.index]),
          ),
          BackIntent: _GuardedAction<BackIntent>(
            onInvoke: (BackIntent intent) {
              // UX_SPEC §2.3: close the top layer first, then pop a detail
              // route, then go to Library, then nothing on desktop.
              if (ref.read(fullPlayerProvider).layerOpen) {
                ref.read(fullPlayerProvider.notifier).closeLayer();
              } else if (ref.read(supportingPaneProvider).isOpen) {
                ref.read(supportingPaneProvider.notifier).close();
              } else if (router.canPop()) {
                router.pop();
              } else if (router.routerDelegate.currentConfiguration.uri.path !=
                  '/library') {
                router.go('/library');
              }
              return null;
            },
          ),
          TogglePaneIntent: _GuardedAction<TogglePaneIntent>(
            enabled: (TogglePaneIntent intent) => _shellFocus(),
            onInvoke: (TogglePaneIntent intent) => togglePane(intent.tab),
          ),
          ToggleFullPlayerIntent: _GuardedAction<ToggleFullPlayerIntent>(
            enabled: (ToggleFullPlayerIntent intent) => _shellFocus(),
            onInvoke: (ToggleFullPlayerIntent intent) => toggleFullPlayer(),
          ),
          CloseTopLayerIntent: _GuardedAction<CloseTopLayerIntent>(
            // Review WP5.1 R2 I1: yield Esc to any open PopupRoute (Dialog,
            // AlertDialog, ModalBottomSheet, PopupMenu) or Scaffold Drawer so
            // WidgetsApp's default Escape -> DismissIntent closes them first.
            enabled: (CloseTopLayerIntent intent) {
              if (!_notInTextField()) {
                return false;
              }
              final BuildContext? focusCtx =
                  FocusManager.instance.primaryFocus?.context;
              if (focusCtx != null) {
                if (ModalRoute.of(focusCtx) is PopupRoute) {
                  return false;
                }
                final ScaffoldState? scaffold = Scaffold.maybeOf(focusCtx);
                if (scaffold != null &&
                    (scaffold.isDrawerOpen || scaffold.isEndDrawerOpen)) {
                  return false;
                }
              }
              return ref.read(fullPlayerProvider).layerOpen ||
                  ref.read(supportingPaneProvider).isOpen ||
                  router
                          .routerDelegate
                          .currentConfiguration
                          .matches
                          .lastOrNull
                          ?.matchedLocation ==
                      PlayerRoutes.fullPlayer;
            },
            onInvoke: (CloseTopLayerIntent intent) {
              // §2.3: Esc closes one transient layer and never switches
              // destination — except the full-player route, which it exits
              // to Library when there is nothing to pop.
              if (ref.read(fullPlayerProvider).layerOpen) {
                ref.read(fullPlayerProvider.notifier).closeLayer();
              } else if (ref.read(supportingPaneProvider).isOpen) {
                ref.read(supportingPaneProvider.notifier).close();
              } else if (router
                      .routerDelegate
                      .currentConfiguration
                      .matches
                      .lastOrNull
                      ?.matchedLocation ==
                  PlayerRoutes.fullPlayer) {
                if (router.canPop()) {
                  router.pop();
                } else {
                  router.go('/library');
                }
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

/// True when primary focus is on the shell, not on an interactive widget (UX_SPEC §9.1).
bool _shellFocus() => !_interactiveFocus();

/// True while a text field has primary focus.
///
/// The tier-2 transports stop here because a text field uses the same chords for editing
/// (Ctrl+←/→ moves by word, Ctrl+Shift+←/→ selects by word); only `Ctrl+F` stays available
/// (UX_SPEC §9.1 rule 2, UX-D32).
bool _notInTextField() => !_textFieldFocus();

bool _textFieldFocus() {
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

/// Whether the focused widget is a control, list item, grid item or text field.
///
/// Flutter's Material controls all sit on one of three focus implementations: `EditableText`
/// (text fields), `InkResponse` (buttons, list tiles, cards, navigation items) or
/// `FocusableActionDetector` (sliders and other custom controls). An ancestor check covers the
/// `Focus` widget each of them builds, whose own context is what `primaryFocus` points at.
bool _interactiveFocus() {
  if (_textFieldFocus()) {
    return true;
  }
  final BuildContext? context = FocusManager.instance.primaryFocus?.context;
  if (context == null) {
    // No widget has focus (or only the root scope): the shell owns the keys.
    return false;
  }
  bool interactive = false;
  context.visitAncestorElements((Element element) {
    final Widget widget = element.widget;
    if (widget is FocusableActionDetector || widget is InkResponse) {
      interactive = true;
      return false;
    }
    return true;
  });
  return interactive;
}
