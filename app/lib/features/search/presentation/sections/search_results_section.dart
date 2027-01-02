/// The results body (UX_SPEC §4.5 S8, §8.1 S8): the type chips, the grouped
/// dense rows in Tracks / Albums / Artists / Playlists order, and the
/// idle / no-hits / error / truncated states. Previous results stay while a
/// new query pends; the progress line appears after 300 ms (§8.1). The
/// reserved YouTube Music group and chip stay hidden until P10 (§2.6).
library;

import 'dart:math' as math;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/presentation/sections/search_group_section.dart';
import 'package:azurose/features/search/presentation/sections/search_recents_section.dart';
import 'package:azurose/features/search/presentation/widgets/search_hit_tile.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Everything below the field: chips, states and groups.
class SearchResultsSection extends ConsumerWidget {
  const SearchResultsSection({
    required this.state,
    required this.highlightedIndex,
    required this.focusNodeFor,
    required this.menuControllerFor,
    required this.wrapRow,
    required this.onActivate,
    required this.onOpen,
    required this.onGoToArtist,
    required this.onTrackTap,
    required this.onRetry,
    required this.onFilterSelected,
    required this.onToggleGroup,
    required this.onRecentSelected,
    required this.onRecentRemoved,
    required this.onRecentsCleared,
    this.scrollController,
    super.key,
  });

  final SearchState state;

  /// Optional controller so keyboard navigation (`Home` / `End`) can bring
  /// unmounted lazy rows into the viewport before focusing them.
  final ScrollController? scrollController;

  /// The flat visible index carrying the highlight (§4.5 top hit).
  final int highlightedIndex;

  /// Per-hit focus node and menu controller, owned by the layout so arrow
  /// traversal can move real focus between rows (§9.3).
  final FocusNode Function(SearchHitRef hit) focusNodeFor;
  final ActionMenuController Function(SearchHitRef hit) menuControllerFor;

  /// Wraps one row with the layout's arrow-key traversal (§9.3).
  final Widget Function(SearchHitRef hit, int flatIndex, Widget child) wrapRow;

  /// Play / queue / play-next dispatch through the search controller.
  final void Function(SearchHitRef hit, SearchActivation mode) onActivate;

  /// Opens a hit's detail route (album, artist, playlist).
  final void Function(SearchHitRef hit) onOpen;

  /// "Go to artist" navigation from a track or album row.
  final void Function(String artistKey) onGoToArtist;

  /// Single-click behaviour for a track hit (the layout owns the
  /// Compact-play vs Expanded-select/double-click-play rule, §7.1).
  final void Function(SearchHitRef hit, int flatIndex) onTrackTap;

  /// The error state's "Try again".
  final VoidCallback onRetry;

  /// A type-chip selection.
  final void Function(SearchTypeFilter filter) onFilterSelected;

  /// "Show all" for one group.
  final void Function(SearchHitKind kind) onToggleGroup;

  /// Recent-search actions on the idle page.
  final void Function(String recent) onRecentSelected;
  final void Function(String recent) onRecentRemoved;
  final VoidCallback onRecentsCleared;

  String _filterLabel(AppLocalizations l10n, SearchTypeFilter filter) =>
      switch (filter) {
        SearchTypeFilter.all => l10n.searchFilterAll,
        SearchTypeFilter.tracks => l10n.libraryTracksTab,
        SearchTypeFilter.albums => l10n.libraryAlbumsTab,
        SearchTypeFilter.artists => l10n.libraryArtistsTab,
        SearchTypeFilter.playlists => l10n.navPlaylists,
      };

  Widget _chips(AppLocalizations l10n, bool wide) {
    final double horizontal = wide ? 24 : 16;
    final Widget row = SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: EdgeInsets.fromLTRB(horizontal, 8, horizontal, 4),
      child: Row(
        children: <Widget>[
          for (final SearchTypeFilter filter in SearchTypeFilter.values)
            Padding(
              padding: const EdgeInsets.only(right: 8),
              child: ChoiceChip(
                label: Text(_filterLabel(l10n, filter)),
                selected: state.filter == filter,
                onSelected: (bool selected) {
                  if (selected) {
                    onFilterSelected(filter);
                  }
                },
              ),
            ),
        ],
      ),
    );
    if (!wide) {
      return row;
    }
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 1168),
        child: SizedBox(width: double.infinity, child: row),
      ),
    );
  }

  Widget _errorBanner(BuildContext context, AppLocalizations l10n, bool wide) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final double horizontal = wide ? 24 : 16;
    return Padding(
      padding: EdgeInsets.fromLTRB(horizontal, 8, horizontal, 0),
      child: Row(
        children: <Widget>[
          Icon(AzuroseIcons.close, color: scheme.error),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              l10n.searchFailed,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: text.bodyMedium?.copyWith(color: scheme.error),
            ),
          ),
          TextButton(onPressed: onRetry, child: Text(l10n.libraryRetry)),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool wide =
        ref.watch(capabilitiesProvider).isDesktop &&
        MediaQuery.sizeOf(context).width >= 600;
    final bool reduceMotion = MediaQuery.disableAnimationsOf(context);
    return AnimatedSwitcher(
      duration: reduceMotion ? Duration.zero : const Duration(milliseconds: 220),
      switchInCurve: Curves.easeOutCubic,
      switchOutCurve: Curves.easeInCubic,
      layoutBuilder: (Widget? current, List<Widget> previous) => Stack(
        fit: StackFit.expand,
        alignment: Alignment.topCenter,
        children: <Widget>[
          for (final Widget p in previous)
            IgnorePointer(
              child: ExcludeFocus(child: TickerMode(enabled: false, child: p)),
            ),
          ?current,
        ],
      ),
      transitionBuilder: (Widget child, Animation<double> animation) {
        if (reduceMotion) {
          return child;
        }
        return FadeTransition(
          opacity: animation,
          child: SlideTransition(
            position: Tween<Offset>(
              begin: const Offset(0, 0.012),
              end: Offset.zero,
            ).animate(animation),
            child: child,
          ),
        );
      },
      child: _stateBody(context, ref, l10n, wide),
    );
  }

  /// One of the empty / recents / loading / error / results states, keyed so
  /// the [AnimatedSwitcher] crossfades only on a state change.
  Widget _stateBody(
    BuildContext context,
    WidgetRef ref,
    AppLocalizations l10n,
    bool wide,
  ) {
    final SearchState state = this.state;
    if (state.isIdle) {
      return KeyedSubtree(
        key: const ValueKey<String>('search-idle'),
        child: SearchRecentsSection(
          recents: state.recents,
          onSelect: onRecentSelected,
          onRemove: onRecentRemoved,
          onClearAll: onRecentsCleared,
          wide: wide,
        ),
      );
    }
    final SearchResults? results = state.results;
    final Widget progress = state.showProgress
        ? const AzuroseLinearProgress()
        : const SizedBox.shrink();
    // Error with nothing to show: the full error state (§8.1 S8).
    if (state.failed && (results == null || results.isEmpty)) {
      return KeyedSubtree(
        key: const ValueKey<String>('search-error'),
        child: Column(
          children: <Widget>[
            _chips(l10n, wide),
            progress,
            Expanded(
              child: StateMessage(
                icon: AzuroseIcons.close,
                title: l10n.searchFailed,
                secondaryLabel: l10n.libraryRetry,
                onSecondary: onRetry,
              ),
            ),
          ],
        ),
      );
    }
    // No hits for the completed query (a pending query keeps showing the
    // previous state until its page arrives, §8.1).
    if (results != null && results.isEmpty && !state.pending) {
      return KeyedSubtree(
        key: const ValueKey<String>('search-empty'),
        child: Column(
          children: <Widget>[
            _chips(l10n, wide),
            progress,
            Expanded(
              child: StateMessage(
                icon: AzuroseIcons.search,
                title: l10n.searchNothingMatches(state.trimmedQuery),
                body: l10n.searchTryFewerWords,
              ),
            ),
          ],
        ),
      );
    }
    // First query still in flight: no spinner, only the delayed progress.
    if (results == null || results.isEmpty) {
      return KeyedSubtree(
        key: const ValueKey<String>('search-loading'),
        child: Column(
          children: <Widget>[
            _chips(l10n, wide),
            progress,
            const Expanded(child: SizedBox.expand()),
          ],
        ),
      );
    }
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    return KeyedSubtree(
      key: const ValueKey<String>('search-results'),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          _chips(l10n, wide),
          progress,
          Expanded(
            child: LayoutBuilder(
              builder: (BuildContext context, BoxConstraints constraints) {
                final double outer = math.max(
                  0,
                  (constraints.maxWidth - 1168) / 2,
                );
                return CustomScrollView(
                  controller: scrollController,
                  scrollCacheExtent: const ScrollCacheExtent.pixels(640),
                  slivers: <Widget>[
                    if (state.failed)
                      SliverPadding(
                        padding: EdgeInsets.symmetric(horizontal: outer),
                        sliver: SliverToBoxAdapter(
                          child: _errorBanner(context, l10n, wide),
                        ),
                      ),
                    ..._groupSlivers(
                      context,
                      l10n,
                      results,
                      playingKey,
                      wide,
                      outer,
                    ),
                    const SliverPadding(padding: EdgeInsets.only(bottom: 16)),
                  ],
                );
              },
            ),
          ),
        ],
      ),
    );
  }

  List<Widget> _groupSlivers(
    BuildContext context,
    AppLocalizations l10n,
    SearchResults results,
    String? playingKey,
    bool wide,
    double outerPadding,
  ) {
    final List<SearchHitRef> hits = visibleSearchHits(state);
    // Precomputed once per build (round-1 nit: indexOf per row was O(n^2)).
    final Map<String, int> indexById = <String, int>{
      for (int i = 0; i < hits.length; i++) hits[i].id: i,
    };
    int flatIndexOf(SearchHitRef hit) => indexById[hit.id] ?? 0;

    Widget tileFor(SearchHitRef hit) {
      final int flatIndex = flatIndexOf(hit);
      return wrapRow(
        hit,
        flatIndex,
        SearchHitTile(
          hit: hit,
          isSelected: flatIndex == highlightedIndex,
          isPlaying: hit.track?.key == playingKey,
          focusNode: focusNodeFor(hit),
          menuController: menuControllerFor(hit),
          onActivate: (SearchActivation mode) => onActivate(hit, mode),
          onOpen: () => onOpen(hit),
          onGoToArtist: onGoToArtist,
          onTrackTap: () => onTrackTap(hit, flatIndex),
        ),
      );
    }

    bool show(SearchHitKind kind) => switch (state.filter) {
      SearchTypeFilter.all => true,
      SearchTypeFilter.tracks => kind == SearchHitKind.track,
      SearchTypeFilter.albums => kind == SearchHitKind.album,
      SearchTypeFilter.artists => kind == SearchHitKind.artist,
      SearchTypeFilter.playlists => kind == SearchHitKind.playlist,
    };

    String? showAllLabel(int total, int initial, SearchHitKind kind) =>
        state.expanded.contains(kind) || total <= initial
        ? null
        : l10n.searchShowAll(total);

    final Map<SearchHitKind, List<SearchHitRef>> byKind =
        <SearchHitKind, List<SearchHitRef>>{};
    for (final SearchHitRef hit in hits) {
      byKind.putIfAbsent(hit.kind, () => <SearchHitRef>[]).add(hit);
    }

    final List<Widget> slivers = <Widget>[];
    void addGroup({
      required SearchHitKind kind,
      required String label,
      required int total,
      required int initial,
      bool truncated = false,
    }) {
      if (!show(kind) || total == 0) {
        return;
      }
      final List<SearchHitRef> groupHits =
          byKind[kind] ?? const <SearchHitRef>[];
      slivers.addAll(
        searchGroupSlivers(
          context: context,
          heading: l10n.searchGroupHeading(label, total),
          itemCount: groupHits.length,
          itemBuilder: (BuildContext context, int i) => tileFor(groupHits[i]),
          outerHorizontalPadding: outerPadding,
          showAllLabel: showAllLabel(total, initial, kind),
          onShowAll: () => onToggleGroup(kind),
          truncatedLabel: truncated ? l10n.searchTruncated(total) : null,
          wide: wide,
        ),
      );
    }

    addGroup(
      kind: SearchHitKind.track,
      label: l10n.libraryTracksTab,
      total: results.tracks.length,
      initial: searchInitialTrackHits,
      truncated: results.truncated.tracks,
    );
    addGroup(
      kind: SearchHitKind.album,
      label: l10n.libraryAlbumsTab,
      total: results.albums.length,
      initial: searchInitialAlbumHits,
      truncated: results.truncated.albums,
    );
    addGroup(
      kind: SearchHitKind.artist,
      label: l10n.libraryArtistsTab,
      total: results.artists.length,
      initial: searchInitialArtistHits,
      truncated: results.truncated.artists,
    );
    addGroup(
      kind: SearchHitKind.playlist,
      label: l10n.navPlaylists,
      total: results.playlists.length,
      initial: searchInitialPlaylistHits,
    );
    return slivers;
  }
}
