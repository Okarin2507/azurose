/// One S6 track row (UX_SPEC §4.4): number, title, a drag handle and a remove button on editable
/// playlists, plus the shared Track catalogue menu.
///
/// The handle exists only on a custom playlist and Favorites; a smart playlist's order comes from
/// its rules, so its rows are read-only (no handle, no remove).
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_track_support.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/widgets/add_to_playlist_dialog.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// A track inside one playlist detail page.
class PlaylistTrackRow extends ConsumerWidget {
  const PlaylistTrackRow({
    required this.track,
    required this.index,
    required this.playlist,
    required this.isPlaying,
    required this.onTap,
    this.onRemove,
    this.onMoveUp,
    this.onMoveDown,
    this.menuController,
    super.key,
  });

  final TrackRow track;

  /// The row's shown index (the play start).
  final int index;
  final PlaylistRef playlist;
  final bool isPlaying;

  /// Modifier-free tap: play from this row.
  final VoidCallback onTap;

  /// Per-row remove; null on a smart playlist (read-only).
  final VoidCallback? onRemove;

  /// `Alt+↑` / `Alt+↓` on an editable row; null at the list edges or when read-only.
  final VoidCallback? onMoveUp;
  final VoidCallback? onMoveDown;
  final ActionMenuController? menuController;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final PlatformCapabilities caps = ref.watch(capabilitiesProvider);
    final bool unsupported = isIosUnsupportedTrack(caps, track);
    final List<String> keys = <String>[track.key];
    final bool editable = !playlist.isSmart;
    final bool compact =
        WindowSizeClass.fromWidth(MediaQuery.sizeOf(context).width) ==
        WindowSizeClass.compact;
    final TagEditorSeed seed = TagEditorSeed(
      title: track.title,
      artist: track.artist,
      album: track.album,
      year: track.year > 0 ? track.year : null,
      track: track.trackNumber > 0 ? track.trackNumber : null,
      disc: track.discNumber > 0 ? track.discNumber : null,
    );
    void editTags() => showTagEditor(context, paths: keys, seed: seed);
    final Widget? handle = editable && !compact
        ? ReorderableDragStartListener(
            index: index,
            child: Tooltip(
              message: l10n.playlistReorderHandle,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8),
                child: Icon(
                  AzuroseIcons.dragIndicator,
                  size: 20,
                  color: Theme.of(
                    context,
                  ).colorScheme.onSurfaceVariant.withValues(alpha: 0.7),
                ),
              ),
            ),
          )
        : null;
    final Widget row = ui.TrackRow(
      title: track.title,
      subtitle: iosTrackSubtitle(
        track.artist,
        unsupported: unsupported,
        label: l10n.iosUnsupportedFormatLabel,
      ),
      number: index + 1,
      durationLabel: formatDuration(track.durationS),
      isPlaying: isPlaying,
      playingSemanticLabel: l10n.trackPlaying,
      onTap: unsupported ? null : onTap,
      onPlay: unsupported ? null : onTap,
      menuController: menuController,
      enableLongPressMenu: !(compact && editable),
      actions: compact
          ? const <Widget>[]
          : <Widget>[
              ?handle,
              if (onRemove != null)
                IconButton(
                  icon: Icon(
                    AzuroseIcons.delete,
                    color: Theme.of(context).colorScheme.onSurfaceVariant,
                  ),
                  iconSize: 18,
                  tooltip: l10n.actionRemoveFromPlaylist,
                  onPressed: onRemove,
                ),
            ],
      menu: ActionMenuButton(
        controller: menuController,
        tooltip: l10n.actionMoreOptions,
        sectionsBuilder: () => TrackActions.menu(
          commands,
          l10n,
          TrackTarget(
            trackKey: track.key,
            title: track.title,
            playable: !unsupported,
            sourceKind: switch (playlist.kind) {
              PlaylistDetailKind.liked => PlaySourceKind.liked,
              PlaylistDetailKind.custom => PlaySourceKind.playlist,
              PlaylistDetailKind.smart => PlaySourceKind.smartPlaylist,
            },
            sourceKey: playlist.id?.toString(),
            contextTrackKeys: null,
            contextStart: null,
            fromPlaylist: true,
            onPlay: unsupported ? null : onTap,
            onAddToPlaylist: () =>
                showAddToPlaylist(context, ref, trackKeys: keys),
            onRemoveFromPlaylist: onRemove,
            onEditTags: editTags,
            onGoToArtist: track.artistKey == null
                ? null
                : () => context.go(LibraryRoutes.artist(track.artistKey!)),
          ),
        ),
      ),
    );
    return CatalogueKeyShortcuts(
      onAddToFavorites: () => commands.toggleLikeTracks(keys),
      onAddToPlaylist: () => showAddToPlaylist(context, ref, trackKeys: keys),
      onPlayNext: unsupported
          ? null
          : () => commands.playNext(keys, confirmation: l10n.snackPlaysNext(1)),
      onAddToQueue: unsupported
          ? null
          : () => commands.addToQueue(
              keys,
              confirmation: l10n.snackAddedToQueue(1),
            ),
      onDelete: onRemove,
      onMoveUp: onMoveUp,
      onMoveDown: onMoveDown,
      onEditTags: editTags,
      child: IosTrackSupport(
        unsupported: unsupported,
        label: l10n.iosUnsupportedFormatLabel,
        child: compact && editable
            ? ReorderableDelayedDragStartListener(index: index, child: row)
            : row,
      ),
    );
  }
}
