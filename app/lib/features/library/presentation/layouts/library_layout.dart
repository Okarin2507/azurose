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
import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter/physics.dart' show SpringSimulation;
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
    with TickerProviderStateMixin {
  late TabController _tabController;
  Duration? _tabDuration;
  late AnimationController _tabTransition;
  int _shownIndex = 0;
  int _transitionFrom = 0;
  int _transitionDirection = 1;
  bool _transitionActive = false;
  bool _desktopWide = false;

  /// Tabs built at least once, kept alive (with their scroll/filter state)
  /// while hidden; desktop switches animate the outgoing and incoming tabs.
  final Set<int> _visited = <int>{};
  final Map<int, GlobalKey> _desktopTabKeys = <int, GlobalKey>{};

  @override
  void initState() {
    super.initState();
    final int initial = widget.initialTabIndex.clamp(0, 2);
    _shownIndex = initial;
    _visited.add(initial);
    _tabTransition = AnimationController.unbounded(vsync: this, value: 1)
      ..addStatusListener((AnimationStatus status) {
        if (status == AnimationStatus.completed &&
            _transitionActive &&
            mounted) {
          setState(() => _transitionActive = false);
        }
      });
    _publishTabToTopBar(initial);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final Duration next = MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : kTabScrollDuration;
    if (_tabDuration != null && next == _tabDuration) {
      return;
    }
    final bool hadController = _tabDuration != null;
    _tabDuration = next;
    final int index = hadController ? _tabController.index : _shownIndex;
    if (hadController) {
      _tabController.removeListener(_onTabControllerChanged);
      _tabController.dispose();
    }
    _tabController = TabController(
      length: 3,
      vsync: this,
      initialIndex: index,
      animationDuration: next,
    )..addListener(_onTabControllerChanged);
    if (hadController && index != _shownIndex) {
      _shownIndex = index;
      _visited.add(index);
      _publishTabToTopBar(index);
    }
  }

  void _onTabControllerChanged() {
    if (!mounted || _tabController.indexIsChanging) {
      return;
    }
    final int next = _tabController.index;
    if (next == _shownIndex) {
      return;
    }
    final int previous = _shownIndex;
    _shownIndex = next;
    _visited.add(next);
    setState(() {});
    _publishTabToTopBar(next);
    if (_desktopWide) {
      _animateDesktopTab(previous, next);
    }
  }

  /// Desktop tab switch: an expressive fade + subtle horizontal slide driven
  /// by the official spatial spring; an instant swap when animations are off.
  void _animateDesktopTab(int from, int to) {
    if (!mounted) {
      return;
    }
    if (MediaQuery.disableAnimationsOf(context)) {
      _transitionActive = false;
      _tabTransition.value = 1;
      return;
    }
    // Desktop top bar orders tabs as Albums(0), Tracks(2), Artists(1), so map
    // raw indices to visual positions before picking slide direction.
    int visualIndex(int raw) => switch (raw) {
      2 => 1,
      1 => 2,
      _ => raw,
    };
    final AzuroseMotion motion = AzuroseMotion.of(context);
    _transitionFrom = from;
    _transitionDirection = visualIndex(to) > visualIndex(from) ? 1 : -1;
    _transitionActive = true;
    _tabTransition.value = 0;
    _tabTransition.animateWith(
      SpringSimulation(motion.spatialDefault, 0, 1, 0),
    );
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
    _tabTransition.dispose();
    super.dispose();
  }

  Widget _tabBody(int index) => switch (index) {
    0 => const AlbumGridSection(),
    1 => const ArtistListSection(),
    _ => const TracksSection(),
  };

  /// Wide-desktop tab stage: only visited tabs are built, and all stay in the
  /// tree (keyed, offstage when hidden) so scroll/filter state survives every
  /// switch, while the outgoing and incoming tabs cross-fade and slide.
  Widget _desktopTabStage() {
    final int current = _tabController.index;
    final List<int> indices = _visited.toList()..sort();
    final List<int> ordered = <int>[
      for (final int i in indices)
        if (i != current) i,
      current,
    ];
    final bool reduceMotion = MediaQuery.disableAnimationsOf(context);
    if (reduceMotion && _transitionActive) {
      _transitionActive = false;
      _tabTransition.value = 1;
    }
    return Stack(
      fit: StackFit.expand,
      children: <Widget>[
        for (final int index in ordered)
          Positioned.fill(
            key: ValueKey<int>(index),
            child: _buildDesktopTab(index, current, reduceMotion),
          ),
      ],
    );
  }

  GlobalKey _desktopTabKey(int index) => _desktopTabKeys.putIfAbsent(
    index,
    () => GlobalKey(debugLabel: 'desktopLibraryTab:$index'),
  );

  Widget _buildDesktopTab(int index, int current, bool reduceMotion) {
    final bool isCurrent = index == current;
    final bool isOutgoing = _transitionActive && index == _transitionFrom;
    final bool animating = _transitionActive && !reduceMotion;
    final Widget body = ExcludeFocus(
      key: _desktopTabKey(index),
      excluding: !isCurrent,
      child: ExcludeSemantics(
        excluding: !isCurrent,
        child: TickerMode(
          enabled: isCurrent,
          child: IgnorePointer(ignoring: !isCurrent, child: _tabBody(index)),
        ),
      ),
    );
    if (!animating || (!isCurrent && !isOutgoing)) {
      return Offstage(offstage: !isCurrent, child: body);
    }
    return AnimatedBuilder(
      animation: _tabTransition,
      child: body,
      builder: (BuildContext context, Widget? child) {
        final double raw = _tabTransition.value;
        final double t = raw.clamp(0.0, 1.0);
        final double opacity = isCurrent ? t : 1 - t;
        final double dx = isCurrent
            ? _transitionDirection * 24 * (1 - raw)
            : -_transitionDirection * 24 * raw;
        final bool visible = isCurrent || opacity > 0;
        return Offstage(
          offstage: !visible,
          child: ClipRect(
            child: Transform.translate(
              offset: Offset(dx, 0),
              child: Opacity(opacity: opacity, child: child),
            ),
          ),
        );
      },
    );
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
      if (_desktopWide) {
        // Desktop tabs animate themselves (the official spring below), so the
        // controller jumps to the new index immediately for a responsive edge.
        _tabController.index = next.index;
      } else {
        _tabController.animateTo(
          next.index,
          curve: AzuroseMotion.of(context).emphasizedDecelerate,
        );
      }
    });
    final bool desktopWide =
        ref.watch(capabilitiesProvider).isDesktop &&
        MediaQuery.sizeOf(context).width >= 600;
    _desktopWide = desktopWide;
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
              child: desktopWide
                  ? _desktopTabStage()
                  : TabBarView(
                      controller: _tabController,
                      physics: compact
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
