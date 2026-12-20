/// The desktop top bar's search pill (D-33, WP5.22): a compact 40 dp
/// `surfaceContainerHigh` stadium `SearchBar` sharing the one query, focus
/// node and field-key behaviour with the Search page and the compact title bar.
library;

import 'dart:async';

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/search/application/search_activation_controller.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The top bar's search pill.
class DesktopTopSearch extends ConsumerStatefulWidget {
  const DesktopTopSearch({
    required this.width,
    required this.isSearchActive,
    super.key,
  });

  /// The pill's width in dp (responsive 140–270 dp).
  final double width;

  /// Whether the current route is Search.
  final bool isSearchActive;

  @override
  ConsumerState<DesktopTopSearch> createState() => _DesktopTopSearchState();
}

class _DesktopTopSearchState extends ConsumerState<DesktopTopSearch> {
  late final TextEditingController _searchController;
  late final bool Function(KeyEvent) _hardwareHandler;
  late final VoidCallback _titleFocusListener;
  late final FocusNode _titleSearchFocus;

  @override
  void initState() {
    super.initState();
    _searchController = TextEditingController(
      text: ref.read(searchControllerProvider).query,
    );
    _hardwareHandler = _onHardwareKey;
    HardwareKeyboard.instance.addHandler(_hardwareHandler);
    _titleFocusListener = _onTitleFieldFocusChanged;
    _titleSearchFocus = ref.read(titleSearchFocusProvider);
    _titleSearchFocus.addListener(_titleFocusListener);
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
    ref.read(fullPlayerProvider.notifier).closeLayer();
    final GoRouter router = ref.read(routerProvider);
    if (router.routerDelegate.currentConfiguration.uri.path != '/search') {
      router.go('/search');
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
    final FocusNode searchFocus = ref.watch(titleSearchFocusProvider);
    final bool active = widget.isSearchActive;
    final double width = MediaQuery.sizeOf(context).width;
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
    ref.listen<int>(searchFocusProvider, (int? previous, int next) {
      if (next == previous || width < 600 || !context.mounted) {
        return;
      }
      final FocusNode node = ref.read(titleSearchFocusProvider);
      if (node.context?.mounted ?? false) {
        node.requestFocus();
      }
    });
    final bool animationsDisabled = MediaQuery.disableAnimationsOf(context);
    return Tooltip(
      message: l10n.titleSearchTooltip,
      child: ListenableBuilder(
        listenable: searchFocus,
        builder: (BuildContext context, Widget? _) {
          final bool lit = active || searchFocus.hasFocus;
          return TweenAnimationBuilder<double>(
            tween: Tween<double>(begin: 0, end: lit ? 1 : 0),
            duration: animationsDisabled ? Duration.zero : Durations.short3,
            curve: Easing.standard,
            builder: (BuildContext context, double t, Widget? child) =>
                DecoratedBox(
                  decoration: ShapeDecoration(
                    color: Color.lerp(
                      scheme.surfaceContainerHigh,
                      scheme.secondaryContainer,
                      t,
                    ),
                    shape: StadiumBorder(
                      side: BorderSide(
                        color: Color.lerp(
                          Colors.transparent,
                          scheme.primary,
                          t,
                        )!,
                        width: 1.5,
                      ),
                    ),
                  ),
                  child: child,
                ),
            child: SizedBox(
              width: widget.width,
              height: 40,
              child: SearchBar(
                controller: _searchController,
                focusNode: searchFocus,
                hintText: l10n.searchHint,
                elevation: const WidgetStatePropertyAll<double>(0),
                backgroundColor: const WidgetStatePropertyAll<Color?>(
                  Colors.transparent,
                ),
                side: const WidgetStatePropertyAll<BorderSide?>(
                  BorderSide.none,
                ),
                leading: Icon(
                  AzuroseIcons.search,
                  size: 20,
                  fill: lit ? 1 : 0,
                  color: lit ? scheme.primary : scheme.onSurfaceVariant,
                ),
                trailing: <Widget>[
                  ListenableBuilder(
                    listenable: _searchController,
                    builder: (BuildContext context, Widget? _) =>
                        _searchController.text.isEmpty
                        ? const SizedBox.shrink()
                        : IconButton(
                            icon: const Icon(AzuroseIcons.close, size: 18),
                            tooltip: MaterialLocalizations.of(
                              context,
                            ).closeButtonTooltip,
                            onPressed: () {
                              _searchController.clear();
                              ref
                                  .read(searchControllerProvider.notifier)
                                  .setQuery('');
                            },
                          ),
                  ),
                ],
                constraints: BoxConstraints(
                  minWidth: widget.width,
                  maxWidth: widget.width,
                  minHeight: 40,
                  maxHeight: 40,
                ),
                padding: const WidgetStatePropertyAll<EdgeInsetsGeometry>(
                  EdgeInsets.symmetric(horizontal: 14),
                ),
                onTap: _goToSearch,
                onChanged: (String value) {
                  ref.read(searchControllerProvider.notifier).setQuery(value);
                  _goToSearch();
                },
                onSubmitted: (String _) => _activateTopHit(),
              ),
            ),
          );
        },
      ),
    );
  }
}
