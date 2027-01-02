/// The shell (S1, UX_SPEC §2.2, §4.1): borderless desktop chrome, adaptive
/// navigation, the page, the supporting pane and the player bar.
///
/// Desktop above 600 dp uses the legacy horizontal top bar (D-33, WP5.22);
/// compact desktop keeps the slim title bar and touch platforms keep their
/// adaptive rail/NavigationBar. The pane pushes the content while ≥ 480 dp
/// remains (inline from 840 dp on desktop) and overlays below that. The wide
/// full player is a content-area layer over the page. WP-DESK-1 animates the
/// inline pane and the layer with official Material springs, honoring
/// `MediaQuery.disableAnimations` for an instant snap.
library;

import 'dart:async';

import 'package:azurose/app/shell/desktop_mini_player_surface.dart';
import 'package:azurose/app/shell/desktop_top_nav.dart';
import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/restored_dialog.dart';
import 'package:azurose/app/shell/shell_navigation.dart';
import 'package:azurose/app/shell/supporting_pane.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/system_back_scope.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/app/shell/title_bar_settings.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/player/presentation/widgets/bar/player_overflow_menu.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/animated_presence.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The composition shell around every destination.
class AppShell extends ConsumerStatefulWidget {
  const AppShell({required this.location, required this.child, super.key});

  final String location;
  final Widget child;

  @override
  ConsumerState<AppShell> createState() => _AppShellState();
}

class _AppShellState extends ConsumerState<AppShell> {
  late final RestoredDialogFlow _restoredDialog = RestoredDialogFlow(ref);

  void _onPaneKey(SupportingPaneTab tab) => paneKeyAction(context, ref, tab);

  void _openFullPlayer() => openFullPlayerAction(context, ref);

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ({
      ProjectionStatus status,
      bool restoredFromBackup,
      bool hasCurrentTrack,
    })
    shellProjection = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => (
          status: s.status,
          restoredFromBackup:
              s.snapshot?.libraryMeta.restoredFromBackup ?? false,
          hasCurrentTrack: s.snapshot?.playback.current != null,
        ),
      ),
    );
    _restoredDialog.maybeShow(
      context,
      shellProjection.restoredFromBackup,
      mounted: () => mounted,
      onRescan: () =>
          ref.read(libraryPlaybackProvider).rescanLibrary().ignore(),
    );
    if (shellProjection.status == ProjectionStatus.stopped) {
      return const Scaffold(body: SizedBox.shrink());
    }
    if (shellProjection.status == ProjectionStatus.failed) {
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
    final bool ytmEnabled = ref.watch(ytmEnabledProvider);
    final int selected = destinationIndexFor(
      widget.location,
      ytmEnabled: ytmEnabled,
    );
    final double width = MediaQuery.sizeOf(context).width;
    final PlatformCapabilities capabilities = ref.watch(capabilitiesProvider);
    final bool isDesktop = capabilities.isDesktop;
    final bool supportsMiniPlayer = capabilities.supportsMiniPlayerWindow;
    if (supportsMiniPlayer && ref.watch(miniPlayerModeProvider)) {
      return const DesktopMiniPlayerSurface();
    }
    final SupportingPaneState pane = ref.watch(supportingPaneProvider);
    final FullPlayerState fullPlayer = ref.watch(fullPlayerProvider);
    final bool layerVisible = fullPlayerLayerVisible(fullPlayer, width);
    final double paneInlineWidth = isDesktop ? 840 : 920;
    final bool paneInline =
        pane.isOpen && width >= paneInlineWidth && !layerVisible;
    final bool paneOverlay =
        pane.isOpen && width >= 840 && width < paneInlineWidth && !layerVisible;

    // The page stays mounted under the layer (scroll/tab state survives);
    // TickerMode/ExcludeSemantics/ExcludeFocus stop it while covered.
    final Widget body = Stack(
      children: <Widget>[
        Row(
          children: <Widget>[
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
            AzuroseAnimatedPresence(
              visible: paneInline,
              snapClosed: paneOverlay,
              builder: (BuildContext context, double t, Widget child) =>
                  ClipRect(
                    child: Align(
                      alignment: Alignment.centerRight,
                      widthFactor: t,
                      child: Opacity(
                        opacity: t,
                        child: Transform.translate(
                          offset: Offset((1 - t) * 16, 0),
                          child: child,
                        ),
                      ),
                    ),
                  ),
              child: const RepaintBoundary(child: SupportingPane()),
            ),
          ],
        ),
        Positioned.fill(
          child: AzuroseAnimatedPresence(
            visible: layerVisible,
            builder: (BuildContext context, double t, Widget child) => Opacity(
              opacity: t,
              child: Transform.translate(
                offset: Offset(0, 12 * (1 - t)),
                child: Transform.scale(scale: 0.975 + 0.025 * t, child: child),
              ),
            ),
            child: const RepaintBoundary(child: FullPlayerLayer()),
          ),
        ),
        Positioned.fill(
          child: AzuroseAnimatedPresence(
            visible: paneOverlay,
            snapClosed: paneInline,
            builder: (BuildContext context, double t, Widget child) => Stack(
              children: <Widget>[
                IgnorePointer(
                  ignoring: !paneOverlay,
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: () =>
                        ref.read(supportingPaneProvider.notifier).close(),
                    child: SizedBox.expand(
                      child: ColoredBox(
                        color: Theme.of(context).colorScheme.scrim
                            .withValues(alpha: 0.32 * t),
                      ),
                    ),
                  ),
                ),
                Align(
                  alignment: Alignment.centerRight,
                  child: Opacity(
                    opacity: t,
                    child: Transform.translate(
                      offset: Offset((1 - t) * 32, 0),
                      child: child,
                    ),
                  ),
                ),
              ],
            ),
            child: const RepaintBoundary(child: SupportingPane(elevation: 8)),
          ),
        ),
      ],
    );

    final Widget scaffold = AdaptiveScaffold(
      destinations: buildDestinations(l10n, ytmEnabled: ytmEnabled),
      selectedIndex: selected,
      onDestinationSelected: (int index) {
        ref.read(fullPlayerProvider.notifier).closeLayer();
        context.go(destinationPathsFor(ytmEnabled: ytmEnabled)[index]);
      },
      useRail: !isDesktop,
      railCollapsed: true,
      showRailToggle: false,
      body: SafeArea(
        top: true,
        bottom:
            layerVisible ||
            (capabilities.isIos &&
                width >= 600 &&
                !shellProjection.hasCurrentTrack),
        left: true,
        right: true,
        child: body,
      ),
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
        if (isDesktop)
          AzuroseAnimatedPresence(
            visible: !layerVisible,
            builder: (BuildContext context, double t, Widget child) => ClipRect(
              child: Align(
                alignment: Alignment.topCenter,
                heightFactor: t,
                child: Opacity(opacity: t, child: child),
              ),
            ),
            child: width >= 600
                ? DesktopTopNav(
                    location: widget.location,
                    ytmEnabled: ytmEnabled,
                    showWindowButtons: ref.watch(titleBarWindowButtonsProvider),
                    isSearchActive:
                        widget.location == '/search' ||
                        widget.location.startsWith('/search/'),
                  )
                : TitleBar(
                    showWindowButtons: ref.watch(titleBarWindowButtonsProvider),
                  ),
          ),
        Expanded(child: scaffold),
      ],
    );

    if (!supportsMiniPlayer) {
      return SystemBackScope(location: widget.location, child: content);
    }
    return PlayerOverflowMenu.provideMiniPlayerToggle(
      onToggle: () =>
          ref.read(miniPlayerModeProvider.notifier).toggle().ignore(),
      child: SystemBackScope(location: widget.location, child: content),
    );
  }
}
