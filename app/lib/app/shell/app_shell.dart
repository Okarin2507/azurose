/// The shell (S1, UX_SPEC §2.2, §4.1): borderless title bar, adaptive
/// navigation, the page, the supporting pane and the player bar.
///
/// `AdaptiveScaffold` (from `azurose_ui`) picks the official navigation
/// component for the window size class and keeps the page's state across a
/// resize. The shell stacks, top to bottom: the desktop title bar (drag,
/// wide search field, window buttons — §2.5, §4.1), the page row (rail,
/// content, and on wide windows the 360 dp "Up next | Lyrics" supporting
/// pane), and the persistent player bar in the full-width bottom slot, so
/// music is always one action away (§3.7 principle 1, UX_SPEC §2.4).
///
/// Pane rules (§2.2): the pane pushes the content while at least 480 dp of
/// content remains (window ≥ 920 dp with the collapsed rail); below that it
/// overlays as a modal side sheet. While the pane is open the Large extended
/// rail auto-collapses to 80 dp (UX-D30, temporary — it does not write the
/// persisted sidebar state). On medium/compact the queue and lyrics toggles
/// open the full-player route instead. On wide windows the full player is
/// a content-area layer (UX-D7, WP5.3): it covers the page (which stays
/// mounted underneath), hides the player bar and the pane, and keeps the
/// rail and title bar; navigating to a destination closes it.
library;

import 'dart:async';

import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/app/shell/restored_dialog.dart';
import 'package:azurose/app/shell/scan_banner.dart';
import 'package:azurose/app/shell/shell_navigation.dart';
import 'package:azurose/app/shell/supporting_pane.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/core/actions/snackbar_host.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The composition shell around every destination.
class AppShell extends ConsumerStatefulWidget {
  const AppShell({required this.location, required this.child, super.key});

  /// The current location, used to highlight the destination.
  final String location;

  /// The routed page.
  final Widget child;

  @override
  ConsumerState<AppShell> createState() => _AppShellState();
}

class _AppShellState extends ConsumerState<AppShell> {
  /// The user's rail state (UX-D2): false = extended on Large. Seeded from
  /// the persisted `SidebarVisible` setting; the toggle updates it locally —
  /// writing it back belongs to the settings feature (WP5.5) / GAP-U1
  /// (WP5.16d), so no ad-hoc settings key is invented here.
  bool _railCollapsedByUser = false;
  bool _railTouched = false;

  /// `ShowTitlebar`: hides the title bar's window buttons (the drag area and
  /// search field stay, UX_SPEC §4.1). Defaults to showing them.
  bool _showTitlebar = true;

  /// The settings generation last re-read; null until the first snapshot
  /// seeds it, so the initial snapshot does not duplicate the initState
  /// read (review WP5.1 Nit 4).
  int? _handledSettingsGeneration;

  /// The restored-from-backup dialog flow (§8.4, WP5.13; extracted to
  /// `restored_dialog.dart` for the size limit, review round 1).
  late final RestoredDialogFlow _restoredDialog = RestoredDialogFlow(ref);

  @override
  void initState() {
    super.initState();
    _handledSettingsGeneration = ref
        .read(projectionProvider)
        .snapshot
        ?.settingsGeneration;
    unawaited(_loadShellSettings());
  }

  Future<void> _loadShellSettings() async {
    try {
      final ShellSettings shell = await ref
          .read(bridgeProvider)
          .shellSettings();
      if (!mounted) {
        return;
      }
      setState(() {
        _showTitlebar = shell.showTitlebar;
        if (!_railTouched) {
          _railCollapsedByUser = !shell.sidebarVisible;
        }
      });
    } on Object catch (error) {
      debugPrint('AppShell: shell settings failed: $error');
    }
  }

  void _onPaneKey(SupportingPaneTab tab) => paneKeyAction(context, ref, tab);

  /// Cover tap / overflow "Full player" (UX-D7; `shell_navigation.dart`).
  void _openFullPlayer() => openFullPlayerAction(context, ref);

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ProjectionState projection = ref.watch(projectionProvider);
    // `ShowTitlebar` can change in Settings (WP5.5): re-read on save. The
    // generation guard keeps this to one read per save.
    ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      final int? generation = next.snapshot?.settingsGeneration;
      final int? handled = _handledSettingsGeneration;
      if (generation == null) {
        return;
      }
      if (handled == null) {
        _handledSettingsGeneration = generation;
      } else if (generation != handled) {
        _handledSettingsGeneration = generation;
        unawaited(_loadShellSettings());
      }
    });
    // Restored-from-backup (§8.4): checked on every build; the flow's
    // guards keep it one-time per session.
    _restoredDialog.maybeShow(
      context,
      projection.snapshot?.libraryMeta.restoredFromBackup ?? false,
      mounted: () => mounted,
      onRescan: () =>
          ref.read(libraryPlaybackProvider).rescanLibrary().ignore(),
    );
    // The bridge stream broke or the engine crashed: one official state
    // surface with a retry (which re-subscribes; every subscription starts
    // with a fresh snapshot). A clean shutdown is `engineStopped`, not a
    // failure, and the app is about to exit.
    if (projection.status == ProjectionStatus.stopped) {
      // The engine stopped before a snapshot arrived: there is nothing to
      // draw while the shutdown observer closes the process.
      return const Scaffold(body: SizedBox.shrink());
    }
    if (projection.status == ProjectionStatus.failed) {
      return Scaffold(
        body: StateMessage(
          icon: AzuroseIcons.close,
          title: l10n.engineDisconnected,
          body: l10n.engineDisconnectedHint,
          actionLabel: l10n.libraryRetry,
          onAction: () => ref.read(projectionProvider.notifier).reconnect(),
        ),
      );
    }
    final int selected = destinationIndexFor(widget.location);
    final bool hasTrack = projection.snapshot?.playback.current != null;
    final double width = MediaQuery.sizeOf(context).width;
    final bool isDesktop = ref.watch(capabilitiesProvider).isDesktop;

    final SupportingPaneState pane = ref.watch(supportingPaneProvider);
    final FullPlayerState fullPlayer = ref.watch(fullPlayerProvider);
    // The wide layer (UX-D7): only Expanded/Large render it (the one
    // predicate, review round 1); narrowed below 840 dp the page and bar
    // simply come back (the layer state is kept, widening restores it).
    final bool layerVisible = fullPlayerLayerVisible(fullPlayer, width);
    // §2.2 pane rule: inline while the content keeps ≥ 480 dp (80 dp rail +
    // 360 dp pane + 480 dp = 920 dp), a modal side sheet below that. The
    // layer carries the same tabs, so the pane hides while it shows.
    final bool paneInline = pane.isOpen && width >= 920 && !layerVisible;
    final bool paneOverlay =
        pane.isOpen && width >= 840 && width < 920 && !layerVisible;
    final bool railCollapsed =
        _railCollapsedByUser || (pane.isOpen && width >= 1200);

    // The body is always this Stack (review WP5.1 I6): the modal pane
    // overlays only the content area — below the title bar, above the
    // player bar — so window controls and transport stay hit-testable, and
    // the page's element (the Row below) never remounts when the overlay
    // opens or closes.
    final Widget body = Stack(
      children: <Widget>[
        Row(
          children: <Widget>[
            // The page stays mounted under the layer (its scroll/tab
            // state survives opening the player); §7.3 rule 5 stops its
            // tickers while hidden, and focus/semantics leave with it so
            // Tab cannot reach the covered page (review round 1, fix 7).
            Expanded(
              child: TickerMode(
                enabled: !layerVisible,
                child: ExcludeSemantics(
                  excluding: layerVisible,
                  child: ExcludeFocus(
                    excluding: layerVisible,
                    child: widget.child,
                  ),
                ),
              ),
            ),
            if (paneInline) const SupportingPane(),
          ],
        ),
        if (layerVisible) const Positioned.fill(child: FullPlayerLayer()),
        if (paneOverlay)
          Positioned.fill(
            child: Stack(
              children: <Widget>[
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () =>
                      ref.read(supportingPaneProvider.notifier).close(),
                  child: SizedBox.expand(
                    child: ColoredBox(
                      color: Theme.of(context).colorScheme.scrim
                          .withValues(alpha: 0.32),
                    ),
                  ),
                ),
                const Align(
                  alignment: Alignment.centerRight,
                  child: SupportingPane(elevation: 8),
                ),
              ],
            ),
          ),
      ],
    );

    final Widget scaffold = AdaptiveScaffold(
      destinations: buildDestinations(l10n),
      selectedIndex: selected,
      onDestinationSelected: (int index) {
        ref.read(fullPlayerProvider.notifier).closeLayer();
        context.go(destinationPaths[index]);
      },
      railCollapsed: railCollapsed,
      onRailMenuPressed: width >= 1200
          ? () {
              _railTouched = true;
              setState(() => _railCollapsedByUser = !_railCollapsedByUser);
            }
          : null,
      railMenuTooltip: railCollapsed
          ? l10n.sidebarExpand
          : l10n.sidebarCollapse,
      body: body,
      // The player bar hides while the wide layer shows (§4.7).
      bottomBar: layerVisible
          ? null
          : PlayerBar(
              onCoverTap: _openFullPlayer,
              onQueuePressed: () => _onPaneKey(SupportingPaneTab.upNext),
              onLyricsPressed: () => _onPaneKey(SupportingPaneTab.lyrics),
              queueActive: pane.isOpen && pane.tab == SupportingPaneTab.upNext,
              lyricsActive: pane.isOpen && pane.tab == SupportingPaneTab.lyrics,
            ),
    );

    final Widget content = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (isDesktop) TitleBar(showWindowButtons: _showTitlebar),
        // §8.4 global state: the non-blocking scan banner rides above every
        // destination (and never in the player bar).
        const ScanBanner(),
        Expanded(child: scaffold),
      ],
    );

    // The host is outside AdaptiveScaffold's Scaffold, so its inset includes
    // the compact NavigationBar (80 dp) as well as the 64 dp mini player or
    // the 88 dp desktop bar (UX_SPEC §10.4 rule 2).
    final bool compact = width < 600;
    final double bottomInset = compact
        ? (hasTrack ? 152 : 88)
        : (hasTrack ? 96 : 8);
    return ActionSnackBarHost(bottomInset: bottomInset, child: content);
  }
}
