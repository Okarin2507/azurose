/// One album hit (UX_SPEC §4.5): a dense row, not a cover card, with its
/// Album catalogue menu (§7.1). A tap / Alt+Enter opens the album (S3);
/// Enter plays it, Shift+Enter queues it, Ctrl+Enter plays it next (§9.3,
/// handled by the shared track row).
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/album_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Material, MaterialType;
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// An album search hit.
class SearchAlbumTile extends ConsumerWidget {
  const SearchAlbumTile({
    required this.album,
    required this.subtitle,
    required this.focusNode,
    required this.menuController,
    required this.isSelected,
    required this.onOpen,
    required this.onPlay,
    required this.onQueue,
    required this.onPlayNext,
    this.onGoToArtist,
    super.key,
  });

  final AlbumSummary album;

  /// Artist · year · track count, already joined.
  final String subtitle;
  final FocusNode focusNode;
  final ActionMenuController menuController;
  final bool isSelected;

  /// Opens S3 (a tap, Alt+Enter, or the menu's Open).
  final VoidCallback onOpen;
  final VoidCallback onPlay;
  final VoidCallback onQueue;
  final VoidCallback onPlayNext;
  final VoidCallback? onGoToArtist;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Material(
      type: MaterialType.transparency,
      child: ui.TrackRow(
        title: album.name,
        subtitle: subtitle,
        coverPath: album.coverThumbPath,
        coverLetter: album.name,
        isSelected: isSelected,
        focusNode: focusNode,
        menuController: menuController,
        onTap: onOpen,
        onPlay: onPlay,
        onPlayNext: onPlayNext,
        onAddToQueue: onQueue,
        menu: ActionMenuButton(
          controller: menuController,
          tooltip: l10n.actionMoreOptions,
          sectionsBuilder: () => AlbumActions.menu(
            ref.read(catalogueCommandsProvider),
            l10n,
            AlbumTarget(
              albumKey: album.key,
              trackCount: album.trackCount,
              onOpen: onOpen,
              onGoToArtist: onGoToArtist,
            ),
          ),
        ),
      ),
    );
  }
}
