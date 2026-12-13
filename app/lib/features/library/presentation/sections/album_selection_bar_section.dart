/// The Albums tab's selection bar (UX_SPEC §4.2): Play / Play next /
/// Add to queue over the selected albums through `TrackScope.albumKeys`,
/// plus the `SelectionActions` overflow menu.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/selection_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/presentation/widgets/selection_bar.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Selection bar for the currently selected shown albums.
class AlbumSelectionBarSection extends ConsumerStatefulWidget {
  const AlbumSelectionBarSection({
    required this.state,
    required this.selection,
    required this.onClear,
    super.key,
  });

  final AlbumsState state;
  final LibrarySelection selection;
  final VoidCallback onClear;

  @override
  ConsumerState<AlbumSelectionBarSection> createState() =>
      _AlbumSelectionBarSectionState();
}

class _AlbumSelectionBarSectionState
    extends ConsumerState<AlbumSelectionBarSection> {
  final ActionMenuController _menuController = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AlbumsState state = widget.state;
    final List<int> indices = widget.selection.ordered
        .where((int i) => i < state.albums.length)
        .toList(growable: false);
    final List<String> keys = <String>[
      for (final int i in indices) state.albums[i].key,
    ];
    final int trackCount = indices.fold<int>(
      0,
      (int sum, int i) => sum + state.albums[i].trackCount,
    );
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final TrackScope scope = TrackScope.albumKeys(keys);
    return SelectionBar(
      count: indices.length,
      onClear: widget.onClear,
      onPlay: () => unawaited(commands.playScope(scope)),
      onPlayNext: () => unawaited(
        commands.playNextScope(
          scope,
          confirmation: l10n.snackPlaysNext(trackCount),
        ),
      ),
      onAddToQueue: () => unawaited(
        commands.addScopeToQueue(
          scope,
          confirmation: l10n.snackAddedToQueue(trackCount),
        ),
      ),
      menu: ActionMenuButton(
        controller: _menuController,
        tooltip: l10n.actionMoreOptions,
        sections: SelectionActions.albumMenu(
          commands,
          l10n,
          SelectionTarget(
            trackKeys: const <String>[],
            albumKeys: keys,
            albumTrackCount: trackCount,
          ),
        ),
      ),
    );
  }
}
