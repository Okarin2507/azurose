/// One upcoming queue row (WP5.4, UX_SPEC §4.6 S9).
///
/// On the shared track-row widget (WP5.0): title/artist/duration, the catalogue
/// menu, and the remove button that shows on hover/focus. The drag handle
/// lives beside the row in the tab (it needs the row's flat index for
/// `ReorderableDragStartListener`). Click and Enter are the caller's
/// callbacks (jump, or selection when modified); Space/long-press toggles
/// selection through the row's own handling. Each row resolves its thumbnail
/// lazily via `queueCoverCacheProvider` (falling back to the source position
/// number, or the music-note glyph in "Play next", while loading or when a
/// track has no cover).
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/actions/queue_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_track_support.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/queue_cover_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// An upcoming queue row with its catalogue menu and remove button.
class QueueRowTile extends ConsumerStatefulWidget {
  const QueueRowTile({
    required this.item,
    required this.number,
    required this.isSelected,
    required this.canMoveUp,
    required this.canMoveDown,
    required this.onTap,
    required this.onToggleSelected,
    required this.onRemove,
    super.key,
  });

  /// The queue row (absolute ref plus track).
  final QueueItem item;

  /// 1-based source position label, or null in "Play next".
  final int? number;

  final bool isSelected;

  /// Menu/keyboard move bounds: the visible upcoming range of the section.
  final bool canMoveUp;
  final bool canMoveDown;

  /// Plain click / Enter (jump, unless modified — the tab decides).
  final VoidCallback onTap;

  /// Space / long-press (multi-select toggle).
  final VoidCallback onToggleSelected;

  /// The hover/focus remove button.
  final VoidCallback onRemove;

  @override
  ConsumerState<QueueRowTile> createState() => _QueueRowTileState();
}

class _QueueRowTileState extends ConsumerState<QueueRowTile> {
  final ActionMenuController _menuController = ActionMenuController();

  void _scheduleCoverRequest(String trackKey) {
    scheduleMicrotask(() {
      if (mounted) {
        ref.read(queueCoverCacheProvider.notifier).request(trackKey);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlatformCapabilities caps = ref.watch(capabilitiesProvider);
    final QueueRef rowRef = widget.item.ref;
    final Track track = widget.item.track;
    final (bool coverKnown, String? coverPath) = ref.watch(
      queueCoverCacheProvider.select(
        (Map<String, String?> cache) =>
            (cache.containsKey(track.key), cache[track.key]),
      ),
    );
    if (!coverKnown) {
      _scheduleCoverRequest(track.key);
    }
    final bool compact =
        WindowSizeClass.fromWidth(MediaQuery.sizeOf(context).width) ==
        WindowSizeClass.compact;
    final bool unsupported = isIosUnsupportedFormat(
      caps,
      key: track.key,
      codec: track.codec,
    );
    void addToPlaylist() => unawaited(
      showAddToPlaylist(context, ref, trackKeys: <String>[track.key]),
    );
    return CatalogueKeyShortcuts(
      onAddToPlaylist: addToPlaylist,
      child: IosTrackSupport(
        unsupported: unsupported,
        label: l10n.iosUnsupportedFormatLabel,
        child: ui.TrackRow(
          title: track.title,
          subtitle:
              iosTrackSubtitle(
                track.artist,
                unsupported: unsupported,
                label: l10n.iosUnsupportedFormatLabel,
              ) ??
              track.artist,
          number: widget.number,
          coverPath: coverPath,
          coverLetter: track.album,
          durationLabel: track.durationS > 0
              ? formatDuration(track.durationS)
              : '',
          isSelected: widget.isSelected,
          playingSemanticLabel: l10n.trackPlaying,
          onTap: unsupported ? null : widget.onTap,
          onPlay: unsupported ? null : widget.onTap,
          onToggleSelected: unsupported || compact
              ? null
              : widget.onToggleSelected,
          enableLongPressMenu: !compact,
          menuController: _menuController,
          menu: ActionMenuButton(
            controller: _menuController,
            tooltip: l10n.actionMoreOptions,
            sections: QueueActions.menu(
              ref.read(catalogueCommandsProvider),
              l10n,
              QueueTarget(
                title: track.title,
                section: rowRef.section,
                index: rowRef.index,
                canMoveUp: widget.canMoveUp,
                canMoveDown: widget.canMoveDown,
                onGoToAlbum: track.albumKey == null
                    ? null
                    : () => context.go(LibraryRoutes.album(track.albumKey!)),
                onGoToArtist: track.artistKey == null
                    ? null
                    : () => context.go(LibraryRoutes.artist(track.artistKey!)),
                onAddToPlaylist: addToPlaylist,
                playable: !unsupported,
              ),
            ),
          ),
          actions: compact
              ? const <Widget>[]
              : <Widget>[
                  IconButton(
                    icon: Icon(
                      AzuroseIcons.delete,
                      color: Theme.of(context).colorScheme.onSurfaceVariant,
                    ),
                    iconSize: 18,
                    tooltip: l10n.actionRemoveFromQueue,
                    onPressed: widget.onRemove,
                  ),
                ],
        ),
      ),
    );
  }
}
