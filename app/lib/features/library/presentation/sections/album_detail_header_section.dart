/// Album detail's header block (UX_SPEC §4.3): the cached album summary when
/// the grid supplied one, track-derived facts otherwise, balanced Play /
/// Shuffle / Add to queue controls, and the management-only Album overflow menu.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/album_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/confirm_dialog.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/album_header_section.dart';
import 'package:azurose/features/library/presentation/widgets/cover_picker_dialog.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Builds the album detail management overflow button (omitting Play / Shuffle
/// / Play next / Add to queue, which live as primary header buttons).
Widget buildAlbumDetailMenuButton({
  required BuildContext context,
  required WidgetRef ref,
  required AlbumTracksState state,
  required String albumKey,
  AlbumSummary? summary,
  ActionMenuController? controller,
}) {
  final AppLocalizations l10n = AppLocalizations.of(context);
  final TrackRow first = state.tracks.first;
  final String title = summary?.name ?? first.album;
  final String artist = summary?.artist ?? first.artist;
  final int year = summary?.year ?? first.year;
  final String? artistKey = summary != null
      ? summary.artistKey
      : first.artistKey;
  void editTags() => unawaited(
    showTagEditor(
      context,
      paths: state.tracks.map((TrackRow t) => t.key).toList(),
      albumKey: albumKey,
      trackCount: state.total,
      seed: TagEditorSeed(
        album: title,
        albumArtist: artist,
        year: year > 0 ? year : null,
      ),
    ),
  );
  Future<void> removeFromLibrary() async {
    final bool confirmed = await showConfirmDialog(
      context,
      title: l10n.confirmRemoveAlbumsTitle(1),
      body: l10n.confirmRemoveAlbumsBody,
      confirmLabel: l10n.commonRemove,
      cancelLabel: l10n.commonCancel,
      destructive: true,
    );
    if (!confirmed || !context.mounted) {
      return;
    }
    final bool deleted = await ref
        .read(catalogueCommandsProvider)
        .deleteAlbums(<({String name, String artist})>[
          (name: title, artist: artist),
        ]);
    if (deleted && context.mounted) {
      context.go(LibraryRoutes.library);
    }
  }

  return ActionMenuButton(
    controller: controller,
    tooltip: l10n.actionMoreOptions,
    sectionsBuilder: () => AlbumActions.menu(
      ref.read(catalogueCommandsProvider),
      l10n,
      AlbumTarget(
        albumKey: albumKey,
        trackCount: state.total,
        onGoToArtist: artistKey == null
            ? null
            : () => context.go(LibraryRoutes.artist(artistKey)),
        onChangeCover: () => showCoverPicker(
          context,
          albumKey: albumKey,
          albumName: title,
          artistName: artist,
        ),
        onEditTags: editTags,
        onRemoveFromLibrary: () => removeFromLibrary().ignore(),
      ),
      includePlayback: false,
    ),
  );
}

/// The header of one album's detail page.
class AlbumDetailHeaderSection extends ConsumerStatefulWidget {
  const AlbumDetailHeaderSection({
    required this.state,
    required this.albumKey,
    this.summary,
    this.showMenu = true,
    super.key,
  });

  final AlbumTracksState state;
  final String albumKey;

  /// The grid's cached summary for this album, when known.
  final AlbumSummary? summary;

  /// Whether the header renders the overflow menu (false on compact where the
  /// AppBar hosts the menu).
  final bool showMenu;

  @override
  ConsumerState<AlbumDetailHeaderSection> createState() =>
      _AlbumDetailHeaderSectionState();
}

class _AlbumDetailHeaderSectionState
    extends ConsumerState<AlbumDetailHeaderSection> {
  final ActionMenuController _menuController = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AlbumTracksState state = widget.state;
    final AlbumSummary? summary = widget.summary;
    final TrackRow first = state.tracks.first;
    final String title = summary?.name ?? first.album;
    final String artist = summary?.artist ?? first.artist;
    final int year = summary?.year ?? first.year;
    final String? quality =
        summary?.quality ?? (first.quality.isNotEmpty ? first.quality : null);
    final bool allLoaded = state.tracks.length >= state.total;
    final double totalDuration = state.tracks.fold<double>(
      0,
      (double sum, TrackRow track) => sum + track.durationS,
    );
    final String metaSuffix = <String>[
      if (year > 0) '$year',
      l10n.albumTrackCount(state.total),
      if (allLoaded && totalDuration > 0) formatDuration(totalDuration),
    ].join(' · ');
    final String? artistKey = summary != null
        ? summary.artistKey
        : first.artistKey;
    void play({bool shuffle = false}) => ref
        .read(libraryPlaybackProvider)
        .playAlbum(widget.albumKey, shuffle: shuffle)
        .ignore();
    void addToQueue() => unawaited(
      ref
          .read(catalogueCommandsProvider)
          .addAlbumToQueue(
            widget.albumKey,
            confirmation: l10n.snackAddedToQueue(state.total),
          ),
    );
    void editTags() => unawaited(
      showTagEditor(
        context,
        paths: state.tracks.map((TrackRow t) => t.key).toList(),
        albumKey: widget.albumKey,
        trackCount: state.total,
        seed: TagEditorSeed(
          album: title,
          albumArtist: artist,
          year: year > 0 ? year : null,
        ),
      ),
    );

    return AlbumHeaderSection(
      coverPath: summary?.coverFullPath ?? first.coverThumbPath,
      title: title,
      artist: artist,
      metaSuffix: metaSuffix,
      quality: quality,
      playEnabled: state.tracks.isNotEmpty,
      onArtistTap: artistKey == null
          ? null
          : () => context.go(LibraryRoutes.artist(artistKey)),
      onPlay: () => play(),
      onShuffle: () => play(shuffle: true),
      onQueue: addToQueue,
      onEditTags: editTags,
      menu: widget.showMenu
          ? buildAlbumDetailMenuButton(
              context: context,
              ref: ref,
              state: state,
              albumKey: widget.albumKey,
              summary: summary,
              controller: _menuController,
            )
          : null,
    );
  }
}
