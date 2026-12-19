/// The Library destination's frame: its title, the in-page Albums / Artists /
/// Tracks tabs (UX_SPEC §2.1, §4.2) and the tab bodies. (The scan banner is a
/// shell-level global state since WP5.13, §8.4.)
///
/// Compact (< 600 dp) follows the Compose 1.0.1 Library screen (WP6.10): a
/// tight header with the live album/track summary and a full-width primary
/// tab row, so more of the first album row fits above the fold. Wide windows
/// keep the left-aligned scrollable tabs of UX_SPEC §4.2.
///
/// The initial tab comes from the `?tab=` query the router passes (deep
/// links and the shot harness use it); tapping a tab is plain UI state and
/// does not rewrite the URL.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/library_tab_controller.dart';
import 'package:azurose/features/library/presentation/sections/album_grid_section.dart';
import 'package:azurose/features/library/presentation/sections/artist_list_section.dart';
import 'package:azurose/features/library/presentation/sections/tracks_section.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Library's header, tab bar and tab views.
class LibraryLayout extends ConsumerStatefulWidget {
  const LibraryLayout({
    this.initialTabIndex = 0,
    this.showStatsAction = false,
    super.key,
  });

  /// The tab selected on first build (from the route's `?tab=` query).
  final int initialTabIndex;

  /// When YTM occupies slot 4 (D-30), compact Library shows a Stats button.
  final bool showStatsAction;

  @override
  ConsumerState<LibraryLayout> createState() => _LibraryLayoutState();
}

class _LibraryLayoutState extends ConsumerState<LibraryLayout>
    with SingleTickerProviderStateMixin {
  late TabController _tabController;

  @override
  void initState() {
    super.initState();
    _tabController = TabController(
      length: 3,
      vsync: this,
      initialIndex: widget.initialTabIndex.clamp(0, 2),
    );
  }

  @override
  void didUpdateWidget(covariant LibraryLayout oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.initialTabIndex != widget.initialTabIndex) {
      _tabController.index = widget.initialTabIndex.clamp(0, 2);
    }
  }

  @override
  void dispose() {
    _tabController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // §9.2 Alt+1…3 and the tab bar share one request: a request is an edge,
    // so it also switches after a local tap that never touched the URL.
    ref.listen<LibraryTabRequest>(libraryTabProvider, (
      LibraryTabRequest? previous,
      LibraryTabRequest next,
    ) {
      if (next.serial == previous?.serial ||
          _tabController.index == next.index) {
        return;
      }
      _tabController.animateTo(next.index);
    });
    final (int, int)? counts = ref.watch(
      projectionProvider.select((ProjectionState s) {
        final meta = s.snapshot?.libraryMeta;
        return meta == null ? null : (meta.albumCount, meta.trackCount);
      }),
    );
    final String? summary = counts == null || (counts.$1 == 0 && counts.$2 == 0)
        ? null
        : '${l10n.artistAlbumCount(counts.$1)} · '
              '${l10n.albumTrackCount(counts.$2)}';
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final bool compact = constraints.maxWidth < 600;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Padding(
              padding: compact
                  ? const EdgeInsets.fromLTRB(16, 12, 8, 0)
                  : const EdgeInsets.fromLTRB(24, 16, 24, 0),
              child: Row(
                children: <Widget>[
                  Expanded(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Text(
                          l10n.navLibrary,
                          style: compact
                              ? Theme.of(context).textTheme.titleLarge
                                    ?.copyWith(fontWeight: FontWeight.w700)
                              : Theme.of(context).textTheme.headlineSmall,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        if (compact && summary != null)
                          Text(
                            summary,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.bodySmall
                                ?.copyWith(
                                  color: Theme.of(context)
                                      .colorScheme
                                      .onSurfaceVariant,
                                ),
                          ),
                      ],
                    ),
                  ),
                  if (widget.showStatsAction && compact)
                    IconButton(
                      icon: const Icon(AzuroseIcons.history),
                      tooltip: l10n.navStats,
                      onPressed: () => context.go(StatsRoutes.stats),
                    ),
                ],
              ),
            ),
            TabBar(
              controller: _tabController,
              // UX_SPEC §4.2 draws the three in-page tabs left-aligned on
              // wide windows. Compact mirrors Compose `PrimaryTabRow`: the
              // three tabs share the full width.
              isScrollable: !compact,
              tabAlignment: compact ? TabAlignment.fill : TabAlignment.start,
              labelPadding: compact
                  ? const EdgeInsets.symmetric(horizontal: 4)
                  : null,
              onTap: (int index) =>
                  ref.read(libraryTabProvider.notifier).select(index),
              tabs: compact
                  ? <Widget>[
                      _compactTab(l10n.libraryAlbumsTab),
                      _compactTab(l10n.libraryArtistsTab),
                      _compactTab(l10n.libraryTracksTab),
                    ]
                  : <Widget>[
                      Tab(text: l10n.libraryAlbumsTab),
                      Tab(text: l10n.libraryArtistsTab),
                      Tab(text: l10n.libraryTracksTab),
                    ],
            ),
            // The scan banner is a shell-level global state (§8.4, WP5.13).
            Expanded(
              child: TabBarView(
                controller: _tabController,
                children: const <Widget>[
                  AlbumGridSection(),
                  ArtistListSection(),
                  TracksSection(),
                ],
              ),
            ),
          ],
        );
      },
    );
  }

  /// A tab label that scales down only when 200 % text would not fit
  /// (Vietnamese at 360 dp), never clipping the text.
  Tab _compactTab(String label) => Tab(
    child: FittedBox(
      fit: BoxFit.scaleDown,
      child: Text(label, maxLines: 1, softWrap: false),
    ),
  );
}
