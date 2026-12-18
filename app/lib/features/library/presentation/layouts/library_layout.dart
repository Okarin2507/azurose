/// The Library destination's frame: its title, the in-page Albums / Artists /
/// Tracks tabs (UX_SPEC §2.1, §4.2) and the tab bodies. (The scan banner is a
/// shell-level global state since WP5.13, §8.4.)
///
/// The initial tab comes from the `?tab=` query the router passes (deep
/// links and the shot harness use it); tapping a tab is plain UI state and
/// does not rewrite the URL.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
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
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double horizontal = constraints.maxWidth >= 600 ? 24 : 16;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Padding(
              padding: EdgeInsets.fromLTRB(horizontal, 16, horizontal, 0),
              child: Row(
                children: <Widget>[
                  Expanded(
                    child: Text(
                      l10n.navLibrary,
                      style: Theme.of(context).textTheme.headlineSmall,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  if (widget.showStatsAction && constraints.maxWidth < 600)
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
              // UX_SPEC §4.2 draws the three in-page tabs left-aligned, not stretched across a
              // 1920 px window. Scrollable + start keeps their natural width at every size class.
              isScrollable: true,
              tabAlignment: TabAlignment.start,
              onTap: (int index) =>
                  ref.read(libraryTabProvider.notifier).select(index),
              tabs: <Widget>[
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
}
