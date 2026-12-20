/// The Library destination's frame: its title, the in-page Albums / Artists /
/// Tracks tabs (UX_SPEC §2.1, §4.2) and the tab bodies. (The scan banner is a
/// shell-level global state since WP5.13, §8.4.)
///
/// Compact (< 600 dp) follows the Compose 1.0.1 Library screen (WP6.10): a
/// tight header with the live album/track summary and a full-width primary
/// tab row, so more of the first album row fits above the fold. Wide desktop
/// windows (D-33, WP5.22) hide the heading and in-page tabs because the
/// horizontal topbar carries Albums / Tracks / Artists; touch tablets keep the
/// wide header and left-aligned scrollable tabs of UX_SPEC §4.2.
///
/// The initial tab comes from the `?tab=` query the router passes (deep
/// links and the shot harness use it); tapping a tab is plain UI state and
/// does not rewrite the URL.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/library/application/library_tab_controller.dart';
import 'package:azurose/features/library/presentation/sections/album_grid_section.dart';
import 'package:azurose/features/library/presentation/sections/artist_list_section.dart';
import 'package:azurose/features/library/presentation/sections/tracks_section.dart';
import 'package:azurose/features/library/presentation/widgets/compact_library_header.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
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
    final int initial = widget.initialTabIndex.clamp(0, 2);
    _tabController = TabController(
      length: 3,
      vsync: this,
      initialIndex: initial,
    );
    _tabController.addListener(_onTabControllerChanged);
    _publishTabToTopBar(initial);
  }

  void _onTabControllerChanged() {
    if (!mounted || _tabController.indexIsChanging) {
      return;
    }
    setState(() {});
    _publishTabToTopBar(_tabController.index);
  }

  @override
  void didUpdateWidget(covariant LibraryLayout oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.initialTabIndex != widget.initialTabIndex) {
      final int next = widget.initialTabIndex.clamp(0, 2);
      _tabController.index = next;
      _publishTabToTopBar(next);
    }
  }

  /// The desktop top bar (D-33) highlights the live Library tab through
  /// [libraryTabProvider]; route-driven tab changes (`?tab=`) update it after
  /// the frame so the provider write never lands inside build.
  void _publishTabToTopBar(int index) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted ||
          _tabController.index != index ||
          ref.read(libraryTabProvider).index == index) {
        return;
      }
      ref.read(libraryTabProvider.notifier).select(index);
    });
  }

  @override
  void dispose() {
    _tabController.removeListener(_onTabControllerChanged);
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
    final bool desktopWide =
        ref.watch(capabilitiesProvider).isDesktop &&
        MediaQuery.sizeOf(context).width >= 600;
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final bool compact = !desktopWide && constraints.maxWidth < 600;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            // D-33 (WP5.22/WP6.11): wide desktop uses the horizontal topbar
            // with Albums / Tracks / Artists pills and no redundant Library
            // heading or in-page TabBar. Compact uses the Compose 1.0.1
            // CompactLibraryHeader (Azurose + summary + Stats/Rescan/Sort)
            // and full-width tab row; wide touch tablets keep the wide header.
            if (!desktopWide) ...<Widget>[
              if (compact)
                CompactLibraryHeader(
                  showStatsAction: widget.showStatsAction,
                  activeTabIndex: _tabController.index,
                )
              else
                Padding(
                  padding: const EdgeInsets.fromLTRB(24, 16, 24, 0),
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
                    ],
                  ),
                ),
              TabBar(
                controller: _tabController,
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
            ],
            // The scan banner is a shell-level global state (§8.4, WP5.13).
            Expanded(
              child: TabBarView(
                controller: _tabController,
                physics: desktopWide
                    ? const NeverScrollableScrollPhysics()
                    : compact
                    ? const PageScrollPhysics()
                    : null,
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
