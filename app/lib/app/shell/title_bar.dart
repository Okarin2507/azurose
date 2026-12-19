/// The borderless desktop title bar (S1, UX_SPEC §4.1, O-06, WP5.1).
///
/// A `surfaceContainerLow` region with a bottom hairline divider that carries
/// the window drag, the wide-window search field (§2.5) and the official
/// minimise / maximise-restore / close `IconButton`s. The GTK operations behind
/// the buttons live in the Linux
/// runner (`azurose/window` channel, `window_controls.dart`); double-clicking
/// the drag area toggles maximisation, like a native title bar. The close
/// button runs the embedder's cancelable exit request itself
/// (`handleRequestAppExit`, then `exitApplication(required)` only on an exit
/// answer) (review r1: `SystemNavigator.pop` on Linux quits the GTK app
/// directly, bypassing the shutdown observer's flush and close-to-tray).
///
/// Desktop windows keep this bar at every size class (§4.1): compact widths
/// show only the app name, the drag area and the window buttons; the search
/// field appears from the medium class up. Touch platforms have no title bar
/// (the shell does not build one there).
library;

import 'dart:async';

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/window_close.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/search/application/search_activation_controller.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_logo.dart';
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

/// The borderless title bar: app logo and name, wide search field, window
/// buttons.
class TitleBar extends ConsumerStatefulWidget {
  const TitleBar({
    required this.showWindowButtons,
    this.showSearchField = true,
    this.isSearchActive = false,
    super.key,
  });

  /// Whether the minimise / maximise / close buttons show (`ShowTitlebar`).
  ///
  /// The drag area stays either way (UX_SPEC §4.1).
  final bool showWindowButtons;

  /// Whether the wide search field builds. The full-player route mounts
  /// its own title bar over the shell's while the shell's is still in
  /// the tree below the pushed route — two fields sharing the one
  /// `titleSearchFocusProvider` node would fight over focus (and swallow
  /// Esc), so the route's bar is drag + window buttons only (WP5.3
  /// review round 1).
  final bool showSearchField;

  /// Whether the current route is Search, so the search pill highlights as
  /// the active destination (WP5.19a: the desktop rail has no Search item,
  /// so the pill carries the selection). Set by the shell from the location.
  final bool isSearchActive;

  /// The bar's height in dp (UX_SPEC §4.1 wireframe).
  static const double height = 48;

  @override
  ConsumerState<TitleBar> createState() => _TitleBarState();
}

class _TitleBarState extends ConsumerState<TitleBar> {
  late final TextEditingController _searchController;

  /// The field-key handler (see [_onHardwareKey]).
  late final bool Function(KeyEvent) _hardwareHandler;

  /// The title-field focus listener (see [_onTitleFieldFocusChanged]).
  late final VoidCallback _titleFocusListener;

  /// The title search focus node, captured in [initState] because `ref`
  /// is unsafe in [dispose] (round-1 fix).
  late final FocusNode _titleSearchFocus;

  @override
  void initState() {
    super.initState();
    // Seeded from the shared search state (WP5.12): the title-bar field and
    // the Search page's compact field are two views of one query (§2.5).
    _searchController = TextEditingController(
      text: ref.read(searchControllerProvider).query,
    );
    _hardwareHandler = _onHardwareKey;
    HardwareKeyboard.instance.addHandler(_hardwareHandler);
    // Regaining the title field (click, Ctrl+F, ↑ from the results) bumps
    // the focus counter so the Search page resets its highlight to the
    // top hit (§4.5, round-1 important). Fires only on a focus gain, so
    // the page's own focus-back request cannot loop.
    _titleFocusListener = _onTitleFieldFocusChanged;
    _titleSearchFocus = ref.read(titleSearchFocusProvider);
    _titleSearchFocus.addListener(_titleFocusListener);
    ref.read(windowControlsProvider).ensureListener();
  }

  void _onTitleFieldFocusChanged() {
    if (_titleSearchFocus.hasFocus) {
      ref.read(searchFocusProvider.notifier).request();
    }
  }

  @override
  void dispose() {
    _titleSearchFocus.removeListener(_titleFocusListener);
    HardwareKeyboard.instance.removeHandler(_hardwareHandler);
    _searchController.dispose();
    super.dispose();
  }

  void _goToSearch() {
    // Same-location case (already on /search): the router listener
    // cannot see a `go` to the current path, so close the layer
    // explicitly or it stays covering the results (round 2, fix 4).
    ref.read(fullPlayerProvider.notifier).closeLayer();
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

  /// Field keys while the title field has focus (UX_SPEC §9.3), via the
  /// shared classifier with the compact field: composing IME input owns
  /// Enter/Esc, modified ↓ is a text-editing key, first Esc clears (focus
  /// stays), Esc on an empty field leaves it. The results live in the
  /// Search page, so ArrowDown bumps the results-focus counter it
  /// listens to.
  bool _onHardwareKey(KeyEvent event) {
    if (event is! KeyDownEvent || !_titleSearchFocus.hasPrimaryFocus) {
      return false;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final SearchFieldKeyAction action = classifySearchFieldKey(
      key: event.logicalKey,
      shift: keyboard.isShiftPressed,
      control: keyboard.isControlPressed,
      alt: keyboard.isAltPressed,
      composing: searchFieldIsComposing(_searchController.value),
    );
    switch (action) {
      case SearchFieldKeyAction.ignore:
        return false;
      case SearchFieldKeyAction.moveIntoResults:
        if (visibleSearchHits(ref.read(searchControllerProvider)).isEmpty) {
          return false;
        }
        ref.read(searchResultsFocusProvider.notifier).request();
        return true;
      case SearchFieldKeyAction.escape:
        if (_searchController.text.isEmpty) {
          _titleSearchFocus.unfocus();
        } else {
          _searchController.clear();
          ref.read(searchControllerProvider.notifier).setQuery('');
        }
        return true;
      case SearchFieldKeyAction.activateTopHit:
        _activateTopHit();
        return true;
    }
  }

  /// Enter in the field activates the top hit; Shift/Ctrl pick queue /
  /// play-next (§5.5), read from the hardware state while Enter is down.
  void _activateTopHit() {
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final SearchActivation mode = keyboard.isControlPressed
        ? SearchActivation.playNext
        : keyboard.isShiftPressed
        ? SearchActivation.queue
        : SearchActivation.play;
    final AppLocalizations l10n = AppLocalizations.of(context);
    unawaited(
      ref
          .read(searchActivationProvider)
          .activateTopHit(
            ref.read(searchControllerProvider),
            mode,
            confirmations: (
              playsNext: l10n.snackPlaysNext,
              addedToQueue: l10n.snackAddedToQueue,
            ),
          ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    // Keep this field's text in step with the shared query (a recent search
    // picked on the page, Esc, …): WP5.12.
    ref.listen<SearchState>(searchControllerProvider, (
      SearchState? previous,
      SearchState next,
    ) {
      if (next.query != _searchController.text) {
        _searchController.value = TextEditingValue(
          text: next.query,
          selection: TextSelection.collapsed(offset: next.query.length),
        );
      }
    });
    // The Search page asks for the field back (↑ on its first row) through
    // the focus counter on wide windows, where this field owns it (§2.5).
    ref.listen<int>(searchFocusProvider, (int? previous, int next) {
      if (next == previous ||
          MediaQuery.sizeOf(context).width < 600 ||
          !context.mounted) {
        return;
      }
      final FocusNode node = ref.read(titleSearchFocusProvider);
      if (node.context?.mounted ?? false) {
        node.requestFocus();
      }
    });
    if (!ref.watch(capabilitiesProvider).isDesktop) {
      return const SizedBox.shrink();
    }
    final WindowControls controls = ref.read(windowControlsProvider);
    final FocusNode searchFocus = ref.watch(titleSearchFocusProvider);
    final double width = MediaQuery.sizeOf(context).width;
    // §2.5: the field lives in the title bar on medium and wide windows; a
    // compact desktop window keeps only the name, drag area and buttons.
    final bool showSearch = widget.showSearchField && width >= 600;
    final bool showMiniButton =
        showSearch && ref.watch(capabilitiesProvider).supportsMiniPlayerWindow;

    final Widget windowButtons = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        if (showMiniButton)
          IconButton(
            icon: const Icon(AzuroseIcons.subtitles),
            tooltip: l10n.playerMiniPlayerTooltip,
            onPressed: () =>
                ref.read(miniPlayerModeProvider.notifier).toggle().ignore(),
          ),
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
          onPressed: closeWindow,
        ),
      ],
    );

    return Material(
      // Tonal title bar that reads as one piece with the rail below it.
      color: scheme.surfaceContainerLow,
      child: DecoratedBox(
        decoration: BoxDecoration(
          border: Border(
            bottom: BorderSide(
              color: scheme.outlineVariant.withValues(alpha: 0.45),
            ),
          ),
        ),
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
                  // The logo joins the name from 480 dp up; below that (with
                  // 200 % text) name + window buttons already fill the bar, so
                  // the bare name keeps the compact bar overflow-free.
                  if (width >= 480) ...<Widget>[
                    const AzuroseLogo(size: 22),
                    const SizedBox(width: 8),
                  ],
                  Text(
                    l10n.appTitle,
                    style: text.titleSmall?.copyWith(color: scheme.onSurface),
                  ),
                  if (showSearch) ...<Widget>[
                    const SizedBox(width: 24),
                    Expanded(
                      child: Align(
                        alignment: Alignment.center,
                        child: SizedBox(
                          width: 560,
                          child: Tooltip(
                            message: l10n.titleSearchTooltip,
                            child: SearchBar(
                              controller: _searchController,
                              focusNode: searchFocus,
                              hintText: l10n.searchHint,
                              // On /search the pill is the selected destination
                              // (the rail has no Search item): secondaryContainer
                              // fill + filled glyph, both official theme APIs.
                              backgroundColor: widget.isSearchActive
                                  ? WidgetStatePropertyAll<Color?>(
                                      scheme.secondaryContainer,
                                    )
                                  : null,
                              leading: Icon(
                                AzuroseIcons.search,
                                fill: widget.isSearchActive ? 1 : 0,
                              ),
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
                                          onPressed: () {
                                            _searchController.clear();
                                            ref
                                                .read(
                                                  searchControllerProvider
                                                      .notifier,
                                                )
                                                .setQuery('');
                                          },
                                        ),
                                ),
                              ],
                              constraints: const BoxConstraints(
                                minWidth: 200,
                                maxWidth: 560,
                                minHeight: 38,
                                maxHeight: 38,
                              ),
                              onTap: _goToSearch,
                              onChanged: (String value) {
                                ref
                                    .read(searchControllerProvider.notifier)
                                    .setQuery(value);
                                _goToSearch();
                              },
                              onSubmitted: (String _) => _activateTopHit(),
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
      ),
    );
  }
}
