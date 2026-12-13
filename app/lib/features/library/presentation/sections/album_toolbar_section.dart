/// The Albums tab's toolbar block (UX_SPEC §4.2): the shared `LibraryToolbar`
/// wired to the albums notifier, with Play/Shuffle over the shown albums.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Filter, chips, sort, view toggle and Play/Shuffle for the Albums tab.
class AlbumToolbarSection extends ConsumerWidget {
  const AlbumToolbarSection({
    required this.state,
    required this.filterController,
    required this.viewMode,
    required this.onViewModeChanged,
    required this.onQueryChanged,
    super.key,
  });

  final AlbumsState state;
  final TextEditingController filterController;
  final LibraryViewMode viewMode;
  final ValueChanged<LibraryViewMode> onViewModeChanged;

  /// Clears any multi-selection (a new query shows a new list).
  final VoidCallback onQueryChanged;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AlbumsController controller = ref.read(albumsProvider.notifier);
    final AlbumFilter filter = state.filter;
    return LibraryToolbar(
      filterController: filterController,
      filterHint: l10n.libraryFilterAlbumsHint,
      onFilterChanged: (String text) {
        onQueryChanged();
        controller.setQuery(
          filter: filter.copyWith(
            text: text.trim().isEmpty ? null : text,
            clearText: text.trim().isEmpty,
          ),
        );
      },
      onClearFilter: () {
        filterController.clear();
        onQueryChanged();
        controller.setQuery(filter: filter.copyWith(clearText: true));
      },
      sort: state.sort,
      onSortChanged: (LibrarySort sort) {
        onQueryChanged();
        controller.setQuery(sort: sort);
      },
      showChips: true,
      chipStates: <LibraryToolbarChip, bool>{
        LibraryToolbarChip.favorites: filter.favorites,
        LibraryToolbarChip.hiRes: filter.hiRes,
        LibraryToolbarChip.lossless: filter.lossless,
        LibraryToolbarChip.dsd: filter.dsd,
        LibraryToolbarChip.recentlyAdded: filter.recentlyAdded,
      },
      onChipChanged: (LibraryToolbarChip chip, bool selected) {
        onQueryChanged();
        controller.setQuery(
          filter: switch (chip) {
            LibraryToolbarChip.favorites => filter.copyWith(
              favorites: selected,
            ),
            LibraryToolbarChip.hiRes => filter.copyWith(hiRes: selected),
            LibraryToolbarChip.lossless => filter.copyWith(lossless: selected),
            LibraryToolbarChip.dsd => filter.copyWith(dsd: selected),
            LibraryToolbarChip.recentlyAdded => filter.copyWith(
              recentlyAdded: selected,
            ),
          },
        );
      },
      showViewToggle: true,
      viewMode: viewMode,
      onViewModeChanged: onViewModeChanged,
      showPlayButtons: true,
      playEnabled: state.total > 0,
      playTooltip: state.total == 0
          ? l10n.libraryNothingToPlay
          : l10n.libraryPlayAlbumsShown(state.total),
      shuffleTooltip: state.total == 0
          ? l10n.libraryNothingToPlay
          : l10n.libraryShuffleAlbumsShown(state.total),
      onPlay: () => ref
          .read(libraryPlaybackProvider)
          .playScope(TrackScope.albums(sort: state.sort, filter: state.filter))
          .ignore(),
      onShuffle: () => ref
          .read(libraryPlaybackProvider)
          .playScope(
            TrackScope.albums(sort: state.sort, filter: state.filter),
            shuffle: true,
          )
          .ignore(),
    );
  }
}
