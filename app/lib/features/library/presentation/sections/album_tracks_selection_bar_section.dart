/// The album detail selection bar (UX_SPEC §4.3): Play / Play next /
/// Add to queue over the selected album tracks, plus the track
/// `SelectionActions` overflow menu.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/selection_actions.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/presentation/widgets/selection_bar.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Selection bar for the currently selected shown album tracks.
class AlbumTracksSelectionBarSection extends ConsumerStatefulWidget {
  const AlbumTracksSelectionBarSection({
    required this.state,
    required this.selection,
    required this.onClear,
    super.key,
  });

  final AlbumTracksState state;
  final LibrarySelection selection;
  final VoidCallback onClear;

  @override
  ConsumerState<AlbumTracksSelectionBarSection> createState() =>
      _AlbumTracksSelectionBarSectionState();
}

class _AlbumTracksSelectionBarSectionState
    extends ConsumerState<AlbumTracksSelectionBarSection> {
  final ActionMenuController _menuController = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AlbumTracksState state = widget.state;
    final List<int> indices = widget.selection.ordered
        .where((int i) => i < state.tracks.length)
        .toList(growable: false);
    final List<String> keys = <String>[
      for (final int i in indices) state.tracks[i].key,
    ];
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    void addToPlaylist() =>
        unawaited(showAddToPlaylist(context, ref, trackKeys: keys));
    void editTags() =>
        unawaited(showTagEditor(context, paths: keys, trackCount: keys.length));
    return SelectionBar(
      count: indices.length,
      onClear: widget.onClear,
      onPlay: () => unawaited(commands.playTracks(trackKeys: keys)),
      onPlayNext: () => unawaited(
        commands.playNext(keys, confirmation: l10n.snackPlaysNext(keys.length)),
      ),
      onAddToQueue: () => unawaited(
        commands.addToQueue(
          keys,
          confirmation: l10n.snackAddedToQueue(keys.length),
        ),
      ),
      onAddToPlaylist: addToPlaylist,
      menu: ActionMenuButton(
        controller: _menuController,
        tooltip: l10n.actionMoreOptions,
        sections: SelectionActions.menu(
          commands,
          l10n,
          SelectionTarget(
            trackKeys: keys,
            onAddToFavorites: () => unawaited(commands.toggleLikeTracks(keys)),
            onAddToPlaylist: addToPlaylist,
            onEditTags: editTags,
          ),
        ),
      ),
    );
  }
}
