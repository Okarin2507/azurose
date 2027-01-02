/// The compact Library header (WP6.11, D-33, Compose 1.0.1
/// `LibraryScreen.kt`): bold "Azurose" title, muted "N albums · M tracks"
/// summary, and 48 dp Stats / Rescan / Sort icon actions.
///
/// Self-contained: it watches the projection counts, scan state and album
/// sort, calls the library playback controller for a rescan, and routes to
/// `/stats` when [showStatsAction] is set. `LibraryLayout` only needs to
/// render `CompactLibraryHeader(showStatsAction: widget.showStatsAction)` on
/// compact widths.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/artists_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/tracks_controller.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The Compose 1.0.1 compact Library header.
class CompactLibraryHeader extends ConsumerStatefulWidget {
  const CompactLibraryHeader({
    this.showStatsAction = false,
    this.activeTabIndex = 0,
    super.key,
  });

  /// When YouTube Music takes slot 4 (D-30), compact Library exposes Stats.
  final bool showStatsAction;

  /// Active Library tab (0 = Albums, 1 = Artists, 2 = Tracks) for the sort menu.
  final int activeTabIndex;

  @override
  ConsumerState<CompactLibraryHeader> createState() =>
      _CompactLibraryHeaderState();
}

class _CompactLibraryHeaderState extends ConsumerState<CompactLibraryHeader> {
  void _setSort(LibrarySort sort) {
    switch (widget.activeTabIndex) {
      case 1:
        ref.read(artistsProvider.notifier).setQuery(sort: sort);
      case 2:
        ref.read(tracksProvider.notifier).setQuery(sort: sort);
      default:
        ref.read(albumsProvider.notifier).setQuery(sort: sort);
    }
  }

  List<UiMenuSection> _sortMenuSections(
    AppLocalizations l10n,
    LibrarySort sort,
  ) {
    final LibrarySortField field = libraryFieldForSort(sort);
    final bool descending = isLibrarySortDescending(sort);
    return <UiMenuSection>[
      UiMenuSection(
        actions: <UiMenuAction>[
          for (final LibrarySortField entry in LibrarySortField.values)
            UiMenuAction(
              label: librarySortFieldLabel(l10n, entry),
              selected: entry == field,
              onSelected: () =>
                  _setSort(librarySortForField(entry, descending: descending)),
            ),
        ],
      ),
      UiMenuSection(
        actions: <UiMenuAction>[
          UiMenuAction(
            label: l10n.librarySortAscending,
            selected: !descending,
            onSelected: () =>
                _setSort(librarySortForField(field, descending: false)),
          ),
          UiMenuAction(
            label: l10n.librarySortDescending,
            selected: descending,
            onSelected: () =>
                _setSort(librarySortForField(field, descending: true)),
          ),
        ],
      ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final (int, int)? counts = ref.watch(
      projectionProvider.select((ProjectionState s) {
        final meta = s.snapshot?.libraryMeta;
        return meta == null ? null : (meta.albumCount, meta.trackCount);
      }),
    );
    final String? summary = counts == null
        ? null
        : '${l10n.artistAlbumCount(counts.$1)} · '
              '${l10n.albumTrackCount(counts.$2)}';
    final bool scanning = ref.watch(
      projectionProvider.select((ProjectionState s) => s.scanProgress != null),
    );
    final LibrarySort sort = switch (widget.activeTabIndex) {
      1 => ref.watch(
        artistsProvider.select(
          (AsyncValue<ArtistsState> state) =>
              state.value?.sort ?? LibrarySort.nameAsc,
        ),
      ),
      2 => ref.watch(
        tracksProvider.select(
          (AsyncValue<TracksState> state) =>
              state.value?.sort ?? LibrarySort.addedDesc,
        ),
      ),
      _ => ref.watch(
        albumsProvider.select(
          (AsyncValue<AlbumsState> state) =>
              state.value?.sort ?? LibrarySort.addedDesc,
        ),
      ),
    };
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 8, 4, 0),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(
                  l10n.appTitle,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: text.titleLarge?.copyWith(fontWeight: FontWeight.w700),
                ),
                if (summary != null)
                  Text(
                    summary,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
              ],
            ),
          ),
          IconButton(
            icon: const Icon(AzuroseIcons.search),
            tooltip: l10n.navSearch,
            onPressed: () => context.go('/search'),
          ),
          IconButton(
            icon: const Icon(AzuroseIcons.refresh),
            tooltip: l10n.libraryRescan,
            onPressed: scanning
                ? null
                : () => ref
                      .read(libraryPlaybackProvider)
                      .rescanLibrary()
                      .ignore(),
          ),
          ActionMenuButton(
            icon: AzuroseIcons.sort,
            tooltip: l10n.librarySortBy(
              librarySortFieldLabel(l10n, libraryFieldForSort(sort)),
            ),
            sectionsBuilder: () => _sortMenuSections(l10n, sort),
          ),
        ],
      ),
    );
  }
}
