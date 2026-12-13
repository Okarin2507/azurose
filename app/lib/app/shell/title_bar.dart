/// The borderless desktop title bar (S1, UX_SPEC §4.1, O-06, WP5.1).
///
/// A `surface` region that carries the window drag, the wide-window search
/// field (§2.5) and the official minimise / maximise-restore / close
/// `IconButton`s. The GTK operations behind the buttons live in the Linux
/// runner (`azurose/window` channel, `window_controls.dart`); double-clicking
/// the drag area toggles maximisation, like a native title bar. The close
/// button exits through `SystemNavigator.pop` so the shutdown observer can
/// flush the session first (the embedder's cancelable exit request).
///
/// Desktop windows keep this bar at every size class (§4.1): compact widths
/// show only the app name, the drag area and the window buttons; the search
/// field appears from the medium class up. Touch platforms have no title bar
/// (the shell does not build one there).
library;

import 'dart:async';

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The title-bar search field's focus node (WP5.1 review I4).
///
/// One node for the app's lifetime, owned here so the global shortcuts can
/// focus the title field directly on medium/wide desktop windows
/// (`Ctrl+F` / `/`): UX_SPEC §2.5 keeps the field in the title bar there, and
/// the Search page must not steal focus back with a duplicate field.
/// Compact and touch windows use the Search page's own field instead.
final Provider<FocusNode> titleSearchFocusProvider = Provider<FocusNode>((
  Ref ref,
) {
  final FocusNode node = FocusNode(debugLabel: 'title-search');
  ref.onDispose(node.dispose);
  return node;
}, name: 'titleSearchFocus');

/// The borderless title bar: app name, wide search field, window buttons.
class TitleBar extends ConsumerStatefulWidget {
  const TitleBar({required this.showWindowButtons, super.key});

  /// Whether the minimise / maximise / close buttons show (`ShowTitlebar`).
  ///
  /// The drag area stays either way (UX_SPEC §4.1).
  final bool showWindowButtons;

  /// The bar's height in dp (UX_SPEC §4.1 wireframe).
  static const double height = 48;

  @override
  ConsumerState<TitleBar> createState() => _TitleBarState();
}

class _TitleBarState extends ConsumerState<TitleBar> {
  final TextEditingController _searchController = TextEditingController();

  @override
  void initState() {
    super.initState();
    ref.read(windowControlsProvider).ensureListener();
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  void _goToSearch() {
    final GoRouter router = ref.read(routerProvider);
    if (router.routerDelegate.currentConfiguration.uri.path != '/search') {
      router.go('/search');
      // Review WP5.1 R2 I2: mounting /search pushes a new MaterialPage whose
      // FocusScope steals primaryFocus from this title-bar field; restore
      // focus to the title bar after the new route's scope settles.
      final FocusNode titleNode = ref.read(titleSearchFocusProvider);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted &&
              (titleNode.context?.mounted ?? false) &&
              titleNode.enclosingScope != null) {
            titleNode.requestFocus();
          }
        });
      });
    }
  }

  Future<void> _close() async {
    try {
      await SystemNavigator.pop();
    } on Object catch (error) {
      debugPrint('TitleBar close failed: $error');
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    if (!ref.watch(capabilitiesProvider).isDesktop) {
      return const SizedBox.shrink();
    }
    final WindowControls controls = ref.read(windowControlsProvider);
    final FocusNode searchFocus = ref.watch(titleSearchFocusProvider);
    final double width = MediaQuery.sizeOf(context).width;
    // §2.5: the field lives in the title bar on medium and wide windows; a
    // compact desktop window keeps only the name, drag area and buttons.
    final bool showSearch = width >= 600;

    final Widget windowButtons = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        IconButton(
          icon: const Icon(AzuroseIcons.minimize),
          tooltip: l10n.windowMinimize,
          onPressed: () => controls.minimize().ignore(),
        ),
        ValueListenableBuilder<bool>(
          valueListenable: controls.maximized,
          builder: (BuildContext context, bool maximized, Widget? _) =>
              IconButton(
                icon: Icon(
                  maximized ? AzuroseIcons.filterNone : AzuroseIcons.maximize,
                ),
                tooltip: maximized ? l10n.windowRestore : l10n.windowMaximize,
                onPressed: () => controls.toggleMaximized().ignore(),
              ),
        ),
        IconButton(
          icon: const Icon(AzuroseIcons.close),
          tooltip: l10n.windowClose,
          onPressed: () => _close().ignore(),
        ),
      ],
    );

    return Material(
      color: scheme.surface,
      child: SizedBox(
        height: TitleBar.height,
        child: Stack(
          children: <Widget>[
            // The drag region fills the bar behind the controls: a pan moves
            // the window, a double-click toggles maximisation (native
            // title-bar behaviour). Buttons and the search field sit above
            // it and keep their own hits.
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
            Row(
              children: <Widget>[
                const SizedBox(width: 16),
                Text(
                  l10n.appTitle,
                  style: text.titleSmall?.copyWith(color: scheme.onSurface),
                ),
                if (showSearch) ...<Widget>[
                  const SizedBox(width: 24),
                  Expanded(
                    child: Align(
                      alignment: Alignment.centerLeft,
                      child: SizedBox(
                        width: 560,
                        child: Tooltip(
                          message: l10n.titleSearchTooltip,
                          child: SearchBar(
                            controller: _searchController,
                            focusNode: searchFocus,
                            hintText: l10n.searchHint,
                            leading: const Icon(AzuroseIcons.search),
                            trailing: <Widget>[
                              ListenableBuilder(
                                listenable: _searchController,
                                builder: (BuildContext context, Widget? _) =>
                                    _searchController.text.isEmpty
                                    ? const SizedBox.shrink()
                                    : IconButton(
                                        icon: const Icon(AzuroseIcons.close),
                                        tooltip: MaterialLocalizations.of(
                                          context,
                                        ).closeButtonTooltip,
                                        onPressed: () =>
                                            _searchController.clear(),
                                      ),
                              ),
                            ],
                            constraints: const BoxConstraints(
                              minWidth: 200,
                              maxWidth: 560,
                              minHeight: 40,
                              maxHeight: 40,
                            ),
                            onTap: _goToSearch,
                            onChanged: (String _) => _goToSearch(),
                            onSubmitted: (String _) => searchFocus.unfocus(),
                          ),
                        ),
                      ),
                    ),
                  ),
                ] else
                  const Spacer(),
                if (widget.showWindowButtons) windowButtons,
              ],
            ),
          ],
        ),
      ),
    );
  }
}
