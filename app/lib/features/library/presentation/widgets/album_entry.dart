/// One album as a grid card or a list row (UX_SPEC §4.2), on the shared
/// `azurose_ui` composites, with its Album catalogue menu (UX_SPEC §7.1)
/// built from `core/actions` — never an ad-hoc menu.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/album_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/core/actions/catalogue_drag_source.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/widgets/cover_picker_dialog.dart';

/// An album, in grid ([grid] true) or list form.
class AlbumEntry extends ConsumerWidget {
  const AlbumEntry({
    required this.album,
    required this.grid,
    required this.cardSubtitle,
    required this.listSubtitle,
    required this.durationLabel,
    required this.onOpen,
    required this.onPlay,
    required this.onToggleSelected,
    required this.onPlayNext,
    required this.onAddToQueue,
    this.selected = false,
    this.selectionMode = false,
    this.artistKey,
    this.dragAlbumKeys,
    this.dragCount,
    this.menuController,
    this.coverDecodeExtent,
    this.compact,
    this.isDesktop,
    super.key,
  });

  final AlbumSummary album;
  final bool grid;

  /// Card subtitle ("Artist · 2024"), already localized.
  final String cardSubtitle;

  /// List-row subtitle (artist, year, quality, track count), already joined.
  final String listSubtitle;
  final String durationLabel;

  /// Modifier-aware open (a plain click opens; Ctrl/Shift select instead).
  final VoidCallback onOpen;
  final VoidCallback onPlay;

  /// Space / checkbox / long-press toggle for this album's shown index.
  final VoidCallback onToggleSelected;
  final VoidCallback onPlayNext;
  final VoidCallback onAddToQueue;

  final bool selected;
  final bool selectionMode;

  /// Folded artist key for Go to artist; null hides that menu entry.
  final String? artistKey;

  /// The albums this card drags when the selection has more than one
  /// (WP5.14); null drags just [album]. The grid passes the selected keys so
  /// one drag carries them all.
  final List<String>? dragAlbumKeys;

  /// The badge count for a multi-album drag (the summed track counts); null
  /// falls back to this album's count.
  final int? dragCount;

  final ActionMenuController? menuController;

  /// Known grid-tile edge; lets CoverImage skip its LayoutBuilder decode path.
  final double? coverDecodeExtent;

  /// Pre-resolved compact width / desktop flags hoisted by the parent section
  /// so scrolling cards skip per-card `MediaQuery` and capability subscriptions.
  final bool? compact;
  final bool? isDesktop;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AlbumSummary album = this.album;
    void openDetail() => context.go(LibraryRoutes.album(album.key));
    final Widget menu = ActionMenuButton(
      controller: menuController,
      tooltip: l10n.actionMoreOptions,
      // Build the catalogue entries only when the menu opens, never for every
      // album card built during a scroll.
      sectionsBuilder: () => AlbumActions.menu(
        ref.read(catalogueCommandsProvider),
        l10n,
        AlbumTarget(
          albumKey: album.key,
          trackCount: album.trackCount,
          onOpen: openDetail,
          onGoToArtist: artistKey == null
              ? null
              : () => context.go(LibraryRoutes.artist(artistKey!)),
          onChangeCover: () => showCoverPicker(
            context,
            albumKey: album.key,
            albumName: album.name,
            artistName: album.artist,
          ),
        ),
      ),
    );
    if (grid) {
      // Compose 1.0.1 compact cards: 2-line title, artist and "year · N tracks"
      // (no codec string). Wide iced 1.0.0 cards: 1-line title and "Artist · year".
      final bool isCompact = compact ?? MediaQuery.sizeOf(context).width < 600;
      final String meta = isCompact
          ? (album.year > 0
                ? '${album.year} · ${l10n.albumTrackCount(album.trackCount)}'
                : l10n.albumTrackCount(album.trackCount))
          : '';
      return CatalogueDragSource(
        drag: _drag(l10n),
        isDesktop: isDesktop,
        child: AlbumCard(
          title: album.name,
          titleMaxLines: isCompact ? 2 : 1,
          subtitle: isCompact ? album.artist : cardSubtitle,
          meta: isCompact ? meta : null,
          coverPath: album.coverThumbPath,
          letter: album.name,
          coverSemanticLabel: album.name,
          coverDecodeExtent: coverDecodeExtent,
          playTooltip: l10n.playerPlay,
          selected: selected,
          selectionMode: selectionMode,
          onSelectionChanged: (_) => onToggleSelected(),
          onOpen: onOpen,
          onPlay: onPlay,
          menuController: menuController,
          menu: menu,
        ),
      );
    }
    return CatalogueDragSource(
      drag: _drag(l10n),
      isDesktop: isDesktop,
      child: ui.TrackRow(
        title: album.name,
        subtitle: listSubtitle,
        coverPath: album.coverThumbPath,
        coverLetter: album.name,
        durationLabel: durationLabel,
        isSelected: selected,
        playingSemanticLabel: l10n.trackPlaying,
        onTap: onOpen,
        onPlay: onPlay,
        onToggleSelected: onToggleSelected,
        onPlayNext: onPlayNext,
        onAddToQueue: onAddToQueue,
        menuController: menuController,
        menu: menu,
      ),
    );
  }

  /// The album drag payload (WP5.14): keys resolve at drop time, so the
  /// payload stays small and no track list is read on the drag start.
  CatalogueDrag _drag(AppLocalizations l10n) {
    final List<String> albumKeys = dragAlbumKeys ?? <String>[album.key];
    final int count = dragCount ?? album.trackCount;
    return CatalogueDrag(
      albumKeys: albumKeys,
      title: album.name,
      subtitle: l10n.playlistSongs(count),
      count: count,
    );
  }
}
