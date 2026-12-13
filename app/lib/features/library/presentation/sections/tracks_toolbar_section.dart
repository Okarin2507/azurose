/// The Tracks tab's toolbar block (UX_SPEC §4.2): the shared `LibraryToolbar`
/// wired to the tracks notifier, with Play/Shuffle over the shown tracks.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/tracks_controller.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Filter, chips, sort and Play/Shuffle for the Tracks tab.
class TracksToolbarSection extends ConsumerWidget {
  const TracksToolbarSection({
    required this.state,
    required this.filterController,
    required this.onQueryChanged,
    super.key,
  });

  final TracksState state;
  final TextEditingController filterController;

  /// Clears any multi-selection (a new query shows a new list).
  final VoidCallback onQueryChanged;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TracksController controller = ref.read(tracksProvider.notifier);
    final TrackFilter filter = state.filter;
    void setFilter(TrackFilter next) {
      onQueryChanged();
      controller.setQuery(filter: next);
    }

    return LibraryToolbar(
      filterController: filterController,
      filterHint: l10n.libraryFilterTracksHint,
      onFilterChanged: (String text) => setFilter(
        filter.copyWith(
          text: text.trim().isEmpty ? null : text,
          clearText: text.trim().isEmpty,
        ),
      ),
      onClearFilter: () {
        filterController.clear();
        setFilter(filter.copyWith(clearText: true));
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
      onChipChanged: (LibraryToolbarChip chip, bool selected) => setFilter(
        switch (chip) {
          LibraryToolbarChip.favorites => filter.copyWith(favorites: selected),
          LibraryToolbarChip.hiRes => filter.copyWith(hiRes: selected),
          LibraryToolbarChip.lossless => filter.copyWith(lossless: selected),
          LibraryToolbarChip.dsd => filter.copyWith(dsd: selected),
          LibraryToolbarChip.recentlyAdded => filter.copyWith(
            recentlyAdded: selected,
          ),
        },
      ),
      showPlayButtons: true,
      playEnabled: state.total > 0,
      playTooltip: state.total == 0
          ? l10n.libraryNothingToPlay
          : l10n.libraryPlayTracksShown(state.total),
      shuffleTooltip: state.total == 0
          ? l10n.libraryNothingToPlay
          : l10n.libraryShuffleTracksShown(state.total),
      onPlay: () => ref
          .read(libraryPlaybackProvider)
          .playScope(
            const TrackScope.all(),
            sort: state.sort,
            filter: state.filter,
          )
          .ignore(),
      onShuffle: () => ref
          .read(libraryPlaybackProvider)
          .playScope(
            const TrackScope.all(),
            sort: state.sort,
            filter: state.filter,
            shuffle: true,
          )
          .ignore(),
    );
  }
}
