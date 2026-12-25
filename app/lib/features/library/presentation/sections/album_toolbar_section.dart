/// The Albums tab's toolbar block (UX_SPEC §4.2): the shared `LibraryToolbar`
/// wired to the albums notifier, with Play/Shuffle over the shown albums.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/presentation/widgets/desktop_library_header.dart';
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
    void onFilterChanged(String text) {
      onQueryChanged();
      controller.setQuery(
        filter: filter.copyWith(
          text: text.trim().isEmpty ? null : text,
          clearText: text.trim().isEmpty,
        ),
      );
    }

    void onClearFilter() {
      filterController.clear();
      onQueryChanged();
      controller.setQuery(filter: filter.copyWith(clearText: true));
    }

    void onSortChanged(LibrarySort sort) {
      onQueryChanged();
      controller.setQuery(sort: sort);
    }

    final Map<LibraryToolbarChip, bool> chipStates = <LibraryToolbarChip, bool>{
      LibraryToolbarChip.favorites: filter.favorites,
      LibraryToolbarChip.hiRes: filter.hiRes,
      LibraryToolbarChip.lossless: filter.lossless,
      LibraryToolbarChip.dsd: filter.dsd,
      LibraryToolbarChip.recentlyAdded: filter.recentlyAdded,
    };
    void onChipChanged(LibraryToolbarChip chip, bool selected) {
      onQueryChanged();
      controller.setQuery(
        filter: switch (chip) {
          LibraryToolbarChip.favorites => filter.copyWith(favorites: selected),
          LibraryToolbarChip.hiRes => filter.copyWith(hiRes: selected),
          LibraryToolbarChip.lossless => filter.copyWith(lossless: selected),
          LibraryToolbarChip.dsd => filter.copyWith(dsd: selected),
          LibraryToolbarChip.recentlyAdded => filter.copyWith(
            recentlyAdded: selected,
          ),
        },
      );
    }

    final bool playEnabled = state.total > 0;
    final String playTooltip = state.total == 0
        ? l10n.libraryNothingToPlay
        : l10n.libraryPlayAlbumsShown(state.total);
    final String shuffleTooltip = state.total == 0
        ? l10n.libraryNothingToPlay
        : l10n.libraryShuffleAlbumsShown(state.total);
    void onPlay() => ref
        .read(libraryPlaybackProvider)
        .playScope(TrackScope.albums(sort: state.sort, filter: state.filter))
        .ignore();
    void onShuffle() => ref
        .read(libraryPlaybackProvider)
        .playScope(
          TrackScope.albums(sort: state.sort, filter: state.filter),
          shuffle: true,
        )
        .ignore();

    final bool desktop =
        ref.watch(capabilitiesProvider).isDesktop &&
        MediaQuery.sizeOf(context).width >= 600;
    if (desktop) {
      return DesktopLibraryHeader(
        filterController: filterController,
        filterHint: l10n.libraryFilterAlbumsHint,
        onFilterChanged: onFilterChanged,
        onClearFilter: onClearFilter,
        sort: state.sort,
        onSortChanged: onSortChanged,
        showChips: true,
        chipStates: chipStates,
        onChipChanged: onChipChanged,
        showViewToggle: true,
        viewMode: viewMode,
        onViewModeChanged: onViewModeChanged,
        showPlayButtons: true,
        showPlayButton: false,
        playEnabled: playEnabled,
        playTooltip: playTooltip,
        shuffleTooltip: shuffleTooltip,
        onPlay: onPlay,
        onShuffle: onShuffle,
      );
    }
    return LibraryToolbar(
      filterController: filterController,
      filterHint: l10n.libraryFilterAlbumsHint,
      onFilterChanged: onFilterChanged,
      onClearFilter: onClearFilter,
      onClearAll: () {
        onQueryChanged();
        ref
            .read(albumsProvider.notifier)
            .setQuery(filter: state.filter.cleared());
      },
      sort: state.sort,
      onSortChanged: onSortChanged,
      showChips: true,
      chipStates: chipStates,
      onChipChanged: onChipChanged,
      showViewToggle: true,
      viewMode: viewMode,
      onViewModeChanged: onViewModeChanged,
      showPlayButtons: true,
      playEnabled: playEnabled,
      playTooltip: playTooltip,
      shuffleTooltip: shuffleTooltip,
      onPlay: onPlay,
      onShuffle: onShuffle,
    );
  }
}
