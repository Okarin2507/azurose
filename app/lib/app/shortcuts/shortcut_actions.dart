/// The `Actions` half of the global keyboard map (WP5.9 review round 1:
/// split from `app_shortcuts.dart` for the §3.8 size limit).
///
/// [AppShortcuts] owns the `Shortcuts` bindings; this file maps each intent
/// to its guarded action, so a disabled action lets the focused widget keep
/// the key (UX_SPEC §9.1 rule 1).
library;

import 'package:azurose/core/actions/focus_guards.dart';
import 'package:azurose/app/shortcuts/shortcut_handlers.dart';
import 'package:azurose/app/shortcuts/shortcut_intents.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Builds the guarded action map for one [AppShortcuts] element.
Map<Type, Action<Intent>> buildShortcutActions(
  WidgetRef ref,
  ShortcutHandlers handlers,
) {
  final PlayerController player = ref.read(playerControllerProvider);

  // The tier-1 key only fires from the shell; the tier-2 chord works anywhere except in a
  // text field or below an open modal layer (UX_SPEC §9.1 rule 2, §9.4).
  bool transportEnabled(bool tier1) =>
      tier1 ? shellHasFocus() : notInTextField() && !modalLayerOpen();

  return <Type, Action<Intent>>{
    TogglePlayPauseIntent: _GuardedAction<TogglePlayPauseIntent>(
      enabled: (TogglePlayPauseIntent intent) => transportEnabled(intent.tier1),
      onInvoke: (TogglePlayPauseIntent intent) =>
          player.togglePlayPause().ignore(),
    ),
    NextTrackIntent: _GuardedAction<NextTrackIntent>(
      enabled: (NextTrackIntent intent) => transportEnabled(intent.tier1),
      onInvoke: (NextTrackIntent intent) => player.next().ignore(),
    ),
    PreviousTrackIntent: _GuardedAction<PreviousTrackIntent>(
      enabled: (PreviousTrackIntent intent) => transportEnabled(intent.tier1),
      onInvoke: (PreviousTrackIntent intent) => player.previous().ignore(),
    ),
    SeekIntent: _GuardedAction<SeekIntent>(
      enabled: (SeekIntent intent) => transportEnabled(intent.tier1),
      onInvoke: (SeekIntent intent) => player.seekBy(intent.deltaS).ignore(),
    ),
    // Ctrl+F always works outside mini mode; `/` is tier 1 (I3).
    FocusSearchIntent: _GuardedAction<FocusSearchIntent>(
      enabled: (FocusSearchIntent intent) => !handlers.inMiniPlayerMode,
      onInvoke: (FocusSearchIntent intent) {
        handlers.focusSearch();
        return null;
      },
    ),
    SlashSearchIntent: _GuardedAction<SlashSearchIntent>(
      enabled: (SlashSearchIntent intent) =>
          !handlers.inMiniPlayerMode && shellHasFocus(),
      onInvoke: (SlashSearchIntent intent) {
        handlers.focusSearch();
        return null;
      },
    ),
    GoToDestinationIntent: _GuardedAction<GoToDestinationIntent>(
      enabled: (GoToDestinationIntent intent) => !handlers.inMiniPlayerMode,
      onInvoke: (GoToDestinationIntent intent) {
        handlers.goToDestination(intent.index);
        return null;
      },
    ),
    BackIntent: _GuardedAction<BackIntent>(
      enabled: (BackIntent intent) => !handlers.inMiniPlayerMode,
      onInvoke: (BackIntent intent) {
        handlers.back();
        return null;
      },
    ),
    TogglePaneIntent: _GuardedAction<TogglePaneIntent>(
      enabled: (TogglePaneIntent intent) =>
          !handlers.inMiniPlayerMode && shellHasFocus(),
      onInvoke: (TogglePaneIntent intent) {
        handlers.togglePane(intent.tab);
        return null;
      },
    ),
    ToggleFullPlayerIntent: _GuardedAction<ToggleFullPlayerIntent>(
      enabled: (ToggleFullPlayerIntent intent) =>
          !handlers.inMiniPlayerMode && shellHasFocus(),
      onInvoke: (ToggleFullPlayerIntent intent) {
        handlers.toggleFullPlayer();
        return null;
      },
    ),
    ToggleVideoPanelIntent: _GuardedAction<ToggleVideoPanelIntent>(
      enabled: (ToggleVideoPanelIntent intent) =>
          handlers.videoPanelToggleEnabled(),
      onInvoke: (ToggleVideoPanelIntent intent) {
        handlers.toggleVideoPanel();
        return null;
      },
    ),
    ToggleMiniPlayerIntent: _GuardedAction<ToggleMiniPlayerIntent>(
      enabled: (ToggleMiniPlayerIntent intent) => handlers.miniPlayerEnabled(),
      onInvoke: (ToggleMiniPlayerIntent intent) {
        handlers.toggleMiniPlayer();
        return null;
      },
    ),
    VolumeStepIntent: _GuardedAction<VolumeStepIntent>(
      enabled: (VolumeStepIntent intent) => transportEnabled(intent.tier1),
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
          !handlers.inMiniPlayerMode && notInTextField() && !modalLayerOpen(),
      onInvoke: (GoToLibraryTabIntent intent) {
        handlers.goToLibraryTab(intent.index);
        return null;
      },
    ),
    RescanLibraryIntent: _GuardedAction<RescanLibraryIntent>(
      enabled: (RescanLibraryIntent intent) =>
          !handlers.inMiniPlayerMode && notInTextField() && !modalLayerOpen(),
      onInvoke: (RescanLibraryIntent intent) {
        handlers.rescanLibrary();
        return null;
      },
    ),
    UndoIntent: _GuardedAction<UndoIntent>(
      enabled: (UndoIntent intent) =>
          !handlers.inMiniPlayerMode && handlers.undoEnabled(),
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
      enabled: (ShowShortcutsIntent intent) => handlers.showShortcutsEnabled(),
      onInvoke: (ShowShortcutsIntent intent) {
        handlers.showShortcuts();
        return null;
      },
    ),
    CloseTopLayerIntent: _GuardedAction<CloseTopLayerIntent>(
      enabled: (CloseTopLayerIntent intent) => handlers.closeTopLayerEnabled(),
      onInvoke: (CloseTopLayerIntent intent) {
        handlers.closeTopLayer();
        return null;
      },
    ),
    // §9.3: the focused row/card already handled the chord if it could; the
    // shell fallback acts on the current track (§9.3, WP5.15b).
    CatalogueAddToPlaylistIntent: _GuardedAction<CatalogueAddToPlaylistIntent>(
      enabled: (CatalogueAddToPlaylistIntent intent) =>
          !handlers.inMiniPlayerMode && handlers.catalogue.fallbackEnabled(),
      onInvoke: (CatalogueAddToPlaylistIntent intent) {
        handlers.catalogue.addCurrentToPlaylist();
        return null;
      },
    ),
    CatalogueToggleFavoriteIntent:
        _GuardedAction<CatalogueToggleFavoriteIntent>(
          enabled: (CatalogueToggleFavoriteIntent intent) =>
              !handlers.inMiniPlayerMode &&
              handlers.catalogue.fallbackEnabled(),
          onInvoke: (CatalogueToggleFavoriteIntent intent) {
            handlers.catalogue.toggleCurrentFavorite();
            return null;
          },
        ),
    CatalogueEditTagsIntent: _GuardedAction<CatalogueEditTagsIntent>(
      enabled: (CatalogueEditTagsIntent intent) =>
          !handlers.inMiniPlayerMode && handlers.catalogue.editTagsEnabled(),
      onInvoke: (CatalogueEditTagsIntent intent) {
        handlers.catalogue.editCurrentTags();
        return null;
      },
    ),
  };
}

/// A `CallbackAction` that can be disabled, so `Shortcuts` falls through to
/// the focused widget. `CallbackAction` always reports itself enabled;
/// overriding `isEnabled` is the documented way to let a key reach the
/// focused control or the outer default shortcuts (UX_SPEC §9.1 rule 1).
final class _GuardedAction<I extends Intent> extends Action<I> {
  _GuardedAction({required this.onInvoke, this.enabled});

  final Object? Function(I intent) onInvoke;
  final bool Function(I intent)? enabled;

  @override
  bool isEnabled(I intent) => enabled?.call(intent) ?? true;

  @override
  Object? invoke(I intent) => onInvoke(intent);
}
