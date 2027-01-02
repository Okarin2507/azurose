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
import 'package:azurose/app/shell/window_buttons.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/library_tab_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/widgets/add_music.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/shortcuts_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/azurose_logo.dart';
import 'package:azurose_ui/widgets/sliding_pill_bar.dart';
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

  void _addMusic(BuildContext context, WidgetRef ref) =>
      unawaited(addMusic(context, ref));

  Widget _iconButton(
    BuildContext context, {
    required IconData icon,
    required String tooltip,
    required VoidCallback? onPressed,
    bool selected = false,
    FocusNode? focusNode,
  }) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return IconButton(
      focusNode: focusNode,
      icon: Icon(icon, fill: selected ? 1 : 0),
      tooltip: tooltip,
      isSelected: selected,
      onPressed: onPressed,
      style: IconButton.styleFrom(
        minimumSize: const Size(40, 40),
        maximumSize: const Size(40, 40),
        padding: EdgeInsets.zero,
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        backgroundColor: Colors.transparent,
        foregroundColor: selected ? scheme.primary : scheme.onSurfaceVariant,
      ),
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
          visualDensity: VisualDensity.standard,
          minimumSize: const Size(0, 38),
          maximumSize: const Size(double.infinity, 38),
          padding: const EdgeInsets.symmetric(horizontal: 10),
          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
          alignment: Alignment.center,
          shape: const StadiumBorder(),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.center,
          children: <Widget>[
            const AzuroseLogo(size: 24),
            if (!compact) ...<Widget>[
              const SizedBox(width: 10),
              Text(
                l10n.appTitle,
                maxLines: 1,
                softWrap: false,
                style: text.titleMedium?.copyWith(
                  color: scheme.onSurface,
                  fontWeight: FontWeight.w700,
                  height: 1.0,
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
    final bool fullButtons = width >= (ytmEnabled ? 1320 : 1220);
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

    final bool playlistsOn =
        location == '/playlists' || location.startsWith('/playlists/');
    final bool statsOn = location == '/stats' || location.startsWith('/stats/');
    final bool ytmOn = location == '/ytm' || location.startsWith('/ytm/');
    final List<SlidingPillItem> navItems = <SlidingPillItem>[
      SlidingPillItem(
        label: l10n.libraryAlbumsTab,
        onTap: () => _openLibraryTab(context, ref, 0),
      ),
      SlidingPillItem(
        label: l10n.libraryTracksTab,
        onTap: () => _openLibraryTab(context, ref, 2),
      ),
      SlidingPillItem(
        label: l10n.libraryArtistsTab,
        onTap: () => _openLibraryTab(context, ref, 1),
      ),
      SlidingPillItem(
        label: l10n.navPlaylists,
        onTap: () => _navigate(context, ref, '/playlists'),
      ),
      SlidingPillItem(
        label: l10n.navStats,
        onTap: () => _navigate(context, ref, '/stats'),
      ),
      if (ytmEnabled)
        SlidingPillItem(
          label: l10n.navYtMusic,
          onTap: () => _navigate(context, ref, '/ytm'),
        ),
    ];
    final int? activeIndex = libraryRoute && libraryTab == 0
        ? 0
        : libraryRoute && libraryTab == 2
        ? 1
        : libraryRoute && libraryTab == 1
        ? 2
        : playlistsOn
        ? 3
        : statsOn
        ? 4
        : ytmEnabled && ytmOn
        ? 5
        : null;

    final bool scanning = ref.watch(
      projectionProvider.select((ProjectionState s) => s.scanProgress != null),
    );
    final Widget addMusic = ActionMenuButton(
      tooltip: l10n.libraryAddMusic,
      sectionsBuilder: () => <UiMenuSection>[
        UiMenuSection(
          actions: <UiMenuAction>[
            UiMenuAction(
              id: 'library.addFolders',
              label: l10n.settingsAddFolders,
              icon: AzuroseIcons.folderOpen,
              onSelected: () => _addMusic(context, ref),
            ),
            UiMenuAction(
              id: 'library.addFiles',
              label: l10n.settingsAddFiles,
              icon: AzuroseIcons.musicNote,
              onSelected: () => unawaited(addMusicFiles(context, ref)),
            ),
          ],
        ),
        UiMenuSection(
          actions: <UiMenuAction>[
            UiMenuAction(
              id: 'library.rescan',
              label: l10n.libraryRescan,
              icon: AzuroseIcons.refresh,
              enabled: !scanning,
              onSelected: () =>
                  ref.read(libraryPlaybackProvider).rescanLibrary().ignore(),
            ),
          ],
        ),
      ],
      triggerBuilder:
          (
            BuildContext context,
            VoidCallback onToggle,
            bool isOpen,
            FocusNode focusNode,
          ) => fullButtons
          ? Tooltip(
              message: l10n.libraryAddMusic,
              child: FilledButton.tonalIcon(
                focusNode: focusNode,
                onPressed: onToggle,
                icon: const Icon(AzuroseIcons.folderOpen, size: 18),
                label: Text(l10n.libraryAddMusic),
                style: FilledButton.styleFrom(
                  visualDensity: VisualDensity.standard,
                  minimumSize: const Size(0, 38),
                  maximumSize: const Size(double.infinity, 38),
                  padding: const EdgeInsets.symmetric(horizontal: 14),
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
              ),
            )
          : _iconButton(
              context,
              focusNode: focusNode,
              icon: AzuroseIcons.folderOpen,
              tooltip: l10n.libraryAddMusic,
              selected: isOpen,
              onPressed: onToggle,
            ),
    );
    final Widget settings = fullButtons
        ? Tooltip(
            message: l10n.navSettings,
            child: settingsOn
                ? FilledButton.tonalIcon(
                    onPressed: () => _navigate(context, ref, '/settings'),
                    icon: const Icon(AzuroseIcons.settings, size: 18),
                    label: Text(l10n.navSettings),
                    style: FilledButton.styleFrom(
                      visualDensity: VisualDensity.standard,
                      minimumSize: const Size(0, 38),
                      maximumSize: const Size(double.infinity, 38),
                      padding: const EdgeInsets.symmetric(horizontal: 14),
                      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                    ),
                  )
                : TextButton.icon(
                    onPressed: () => _navigate(context, ref, '/settings'),
                    icon: const Icon(AzuroseIcons.settings, size: 18),
                    label: Text(l10n.navSettings),
                    style: TextButton.styleFrom(
                      visualDensity: VisualDensity.standard,
                      minimumSize: const Size(0, 38),
                      maximumSize: const Size(double.infinity, 38),
                      padding: const EdgeInsets.symmetric(horizontal: 12),
                      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                    ),
                  ),
          )
        : _iconButton(
            context,
            icon: AzuroseIcons.settings,
            tooltip: l10n.navSettings,
            selected: settingsOn,
            onPressed: () => _navigate(context, ref, '/settings'),
          );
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
              Positioned.fill(
                child: Padding(
                  padding: EdgeInsets.fromLTRB(
                    16,
                    0,
                    showWindowButtons ? 10 : 16,
                    0,
                  ),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.center,
                    children: <Widget>[
                      Expanded(
                        child: Row(
                          crossAxisAlignment: CrossAxisAlignment.center,
                          children: <Widget>[
                            _brand(context, l10n, compactBrand),
                            const SizedBox(width: 6),
                            Flexible(
                              child: SingleChildScrollView(
                                scrollDirection: Axis.horizontal,
                                physics: const ClampingScrollPhysics(),
                                child: SlidingPillBar(
                                  items: navItems,
                                  activeIndex: activeIndex,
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
                      const SizedBox(width: 4),
                      settings,
                      if (showWindowButtons) ...<Widget>[
                        const SizedBox(width: 4),
                        const WindowButtons(),
                      ],
                    ],
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
