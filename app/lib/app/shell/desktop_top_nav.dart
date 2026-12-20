/// The desktop horizontal top bar (D-33, WP5.22), matching the legacy iced
/// 1.0 top bar: the Azurose brand button (keyboard shortcuts), the horizontal
/// nav pills for Library modes / Playlists / Stats / YT Music, a flexible
/// window-drag area, the search pill, Add music, Settings, mini-player and
/// window controls. The bar replaces the desktop left rail above 600 dp while
/// the compact class keeps the slim [TitleBar]. Official `material_ui`
/// components only, styled through the theme colour and text roles.
library;

import 'dart:async';

import 'package:azurose/app/shell/desktop_top_search.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/window_close.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/library_tab_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/shortcuts_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_logo.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Height of the horizontal desktop top bar (legacy iced `TOPBAR_HEIGHT`).
const double desktopTopNavHeight = 64;

/// The horizontal desktop top bar.
class DesktopTopNav extends ConsumerWidget {
  const DesktopTopNav({
    required this.location,
    required this.ytmEnabled,
    required this.showWindowButtons,
    required this.isSearchActive,
    super.key,
  });

  /// The current route path (highlighting the active nav pill).
  final String location;

  /// Whether the YT Music destination pill shows (D-30).
  final bool ytmEnabled;

  /// Whether the minimise / maximise / close controls show (`ShowTitlebar`).
  final bool showWindowButtons;

  /// Whether the current route is Search, lighting up the search pill.
  final bool isSearchActive;

  void _navigate(BuildContext context, WidgetRef ref, String path) {
    ref.read(fullPlayerProvider.notifier).closeLayer();
    context.go(path);
  }

  void _openLibraryTab(BuildContext context, WidgetRef ref, int index) {
    ref.read(fullPlayerProvider.notifier).closeLayer();
    ref.read(libraryTabProvider.notifier).select(index);
    final String tab = switch (index) {
      1 => 'artists',
      2 => 'tracks',
      _ => 'albums',
    };
    context.go(LibraryRoutes.libraryTab(tab));
  }

  void _addMusic(WidgetRef ref, AppLocalizations l10n) {
    unawaited(
      ref
          .read(libraryPlaybackProvider)
          .pickAndScanMusicFolders(
            failureText: l10n.libraryAddMusicFailed,
            unavailableText: l10n.libraryAddMusicUnavailable,
          ),
    );
  }

  Widget _iconButton({
    required IconData icon,
    required String tooltip,
    required VoidCallback? onPressed,
    bool selected = false,
  }) => IconButton(
    icon: Icon(icon, fill: selected ? 1 : 0),
    tooltip: tooltip,
    isSelected: selected,
    onPressed: onPressed,
    style: IconButton.styleFrom(
      minimumSize: const Size(40, 40),
      maximumSize: const Size(40, 40),
      padding: EdgeInsets.zero,
      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
    ),
  );

  Widget _navPill(
    BuildContext context,
    String label, {
    required bool active,
    required VoidCallback onTap,
  }) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextStyle? labelStyle = Theme.of(
      context,
    ).textTheme.labelLarge?.copyWith(fontWeight: FontWeight.w700);
    if (active) {
      return FilledButton.tonal(
        onPressed: onTap,
        style: FilledButton.styleFrom(
          backgroundColor: scheme.secondaryContainer,
          foregroundColor: scheme.onSecondaryContainer,
          minimumSize: const Size(0, 38),
          padding: const EdgeInsets.symmetric(horizontal: 16),
          shape: const StadiumBorder(),
          textStyle: labelStyle,
        ),
        child: Text(label),
      );
    }
    return TextButton(
      onPressed: onTap,
      style: TextButton.styleFrom(
        foregroundColor: scheme.onSurfaceVariant,
        minimumSize: const Size(0, 38),
        padding: const EdgeInsets.symmetric(horizontal: 16),
        shape: const StadiumBorder(),
        textStyle: labelStyle,
      ),
      child: Text(label),
    );
  }

  Widget _brand(BuildContext context, AppLocalizations l10n, bool compact) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    return Tooltip(
      message: l10n.shortcutsSheet,
      child: TextButton(
        onPressed: () => showShortcutsDialog(context),
        style: TextButton.styleFrom(
          foregroundColor: scheme.onSurface,
          minimumSize: const Size(0, 40),
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
          shape: const StadiumBorder(),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            const AzuroseLogo(size: 26),
            if (!compact) ...<Widget>[
              const SizedBox(width: 10),
              Text(
                l10n.appTitle,
                style: text.titleMedium?.copyWith(
                  color: scheme.onSurface,
                  fontWeight: FontWeight.w700,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final double width = MediaQuery.sizeOf(context).width;
    final int libraryTab = ref.watch(libraryTabProvider).index;
    final bool libraryRoute =
        location == '/library' || location.startsWith('/library/');
    final bool showMini = ref.watch(capabilitiesProvider).supportsMiniPlayerWindow;
    final bool fullButtons =
        width >= (ytmEnabled ? (showMini ? 1360 : 1240) : (showMini ? 1240 : 1140));
    final bool compactBrand = width < 820;
    final bool settingsOn =
        location == '/settings' || location.startsWith('/settings/');
    final double searchWidth = width >= 1440
        ? 270
        : width >= 1200
        ? 230
        : width >= 900
        ? 180
        : 140;
    final WindowControls controls = ref.read(windowControlsProvider);
    controls.ensureListener();

    final List<Widget> navItems = <Widget>[
      _navPill(
        context,
        l10n.libraryAlbumsTab,
        active: libraryRoute && libraryTab == 0,
        onTap: () => _openLibraryTab(context, ref, 0),
      ),
      const SizedBox(width: 4),
      _navPill(
        context,
        l10n.libraryTracksTab,
        active: libraryRoute && libraryTab == 2,
        onTap: () => _openLibraryTab(context, ref, 2),
      ),
      const SizedBox(width: 4),
      _navPill(
        context,
        l10n.libraryArtistsTab,
        active: libraryRoute && libraryTab == 1,
        onTap: () => _openLibraryTab(context, ref, 1),
      ),
      const SizedBox(width: 4),
      _navPill(
        context,
        l10n.navPlaylists,
        active:
            location == '/playlists' || location.startsWith('/playlists/'),
        onTap: () => _navigate(context, ref, '/playlists'),
      ),
      const SizedBox(width: 4),
      _navPill(
        context,
        l10n.navStats,
        active: location == '/stats' || location.startsWith('/stats/'),
        onTap: () => _navigate(context, ref, '/stats'),
      ),
      if (ytmEnabled) ...<Widget>[
        const SizedBox(width: 4),
        _navPill(
          context,
          l10n.navYtMusic,
          active: location == '/ytm' || location.startsWith('/ytm/'),
          onTap: () => _navigate(context, ref, '/ytm'),
        ),
      ],
    ];

    final Widget addMusic = fullButtons
        ? Tooltip(
            message: l10n.libraryAddMusic,
            child: FilledButton.tonalIcon(
              onPressed: () => _addMusic(ref, l10n),
              icon: const Icon(AzuroseIcons.folderOpen, size: 18),
              label: Text(l10n.libraryAddMusic),
            ),
          )
        : _iconButton(
            icon: AzuroseIcons.folderOpen,
            tooltip: l10n.libraryAddMusic,
            onPressed: () => _addMusic(ref, l10n),
          );
    final Widget settings = fullButtons
        ? Tooltip(
            message: l10n.navSettings,
            child: settingsOn
                ? FilledButton.tonalIcon(
                    onPressed: () => _navigate(context, ref, '/settings'),
                    icon: const Icon(AzuroseIcons.settings, size: 18),
                    label: Text(l10n.navSettings),
                  )
                : TextButton.icon(
                    onPressed: () => _navigate(context, ref, '/settings'),
                    icon: const Icon(AzuroseIcons.settings, size: 18),
                    label: Text(l10n.navSettings),
                  ),
          )
        : _iconButton(
            icon: AzuroseIcons.settings,
            tooltip: l10n.navSettings,
            selected: settingsOn,
            onPressed: () => _navigate(context, ref, '/settings'),
          );
    final Widget windowButtons = showWindowButtons
        ? Row(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              _iconButton(
                icon: AzuroseIcons.minimize,
                tooltip: l10n.windowMinimize,
                onPressed: () => controls.minimize().ignore(),
              ),
              ValueListenableBuilder<bool>(
                valueListenable: controls.maximized,
                builder: (BuildContext context, bool maximized, Widget? _) =>
                    _iconButton(
                      icon: maximized
                          ? AzuroseIcons.filterNone
                          : AzuroseIcons.maximize,
                      tooltip: maximized
                          ? l10n.windowRestore
                          : l10n.windowMaximize,
                      onPressed: () => controls.toggleMaximized().ignore(),
                    ),
              ),
              _iconButton(
                icon: AzuroseIcons.close,
                tooltip: l10n.windowClose,
                onPressed: closeWindow,
              ),
            ],
          )
        : const SizedBox.shrink();

    return Material(
      color: scheme.surface,
      child: DecoratedBox(
        decoration: BoxDecoration(
          border: Border(
            bottom: BorderSide(
              color: scheme.outlineVariant.withValues(alpha: 0.35),
            ),
          ),
        ),
        child: SizedBox(
          height: desktopTopNavHeight,
          child: Stack(
            children: <Widget>[
              Positioned.fill(
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onPanStart: (DragStartDetails details) => controls
                      .startMove(
                        details.globalPosition.dx,
                        details.globalPosition.dy,
                      )
                      .ignore(),
                  onDoubleTap: () => controls.toggleMaximized().ignore(),
                  child: const SizedBox.expand(),
                ),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 0, 10, 0),
                child: Row(
                  children: <Widget>[
                    Expanded(
                      child: Row(
                        children: <Widget>[
                          _brand(context, l10n, compactBrand),
                          const SizedBox(width: 6),
                          Flexible(
                            child: SingleChildScrollView(
                              scrollDirection: Axis.horizontal,
                              physics: const ClampingScrollPhysics(),
                              child: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: navItems,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 8),
                    DesktopTopSearch(
                      width: searchWidth,
                      isSearchActive: isSearchActive,
                    ),
                    const SizedBox(width: 8),
                    addMusic,
                    const SizedBox(width: 2),
                    settings,
                    if (showMini) ...<Widget>[
                      const SizedBox(width: 2),
                      _iconButton(
                        icon: AzuroseIcons.subtitles,
                        tooltip: l10n.playerMiniPlayerTooltip,
                        onPressed: () => ref
                            .read(miniPlayerModeProvider.notifier)
                            .toggle()
                            .ignore(),
                      ),
                    ],
                    if (showWindowButtons) ...<Widget>[
                      const SizedBox(width: 4),
                      windowButtons,
                    ],
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
