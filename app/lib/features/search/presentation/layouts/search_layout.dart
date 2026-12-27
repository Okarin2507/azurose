/// The Search destination's frame (UX_SPEC §2.5, §4.5, §9.3).
///
/// On compact/touch widths the page owns the field; on medium/wide desktop
/// windows the title bar owns it and this layout renders only the results
/// body below it. The layout owns the keyboard traversal state the spec
/// pins down: ↓ in the field moves into the results, ↑ on the first row
/// goes back to the field (through the focus counter on wide windows,
/// whose field the title bar owns), Enter activates the top hit, and
/// Esc in the field clears it and leaves it.
library;

import 'dart:async';

import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/transient_back_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/application/search_activation_controller.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:azurose/features/search/presentation/sections/search_group_section.dart';
import 'package:azurose/features/search/presentation/sections/search_results_section.dart';
import 'package:azurose/features/search/presentation/widgets/search_field.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The adaptive search frame.
class SearchLayout extends ConsumerStatefulWidget {
  const SearchLayout({required this.showField, super.key});

  /// Whether the page owns the field (compact/touch, §2.5).
  final bool showField;

  @override
  ConsumerState<SearchLayout> createState() => _SearchLayoutState();
}

class _SearchLayoutState extends ConsumerState<SearchLayout> {
  late final TransientBackController _back;
  final FocusNode _fieldFocusNode = FocusNode(debugLabel: 'search');
  late final TextEditingController _fieldController;
  final Map<String, FocusNode> _rowFocusNodes = <String, FocusNode>{};
  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};
  /// The flat visible index carrying the highlight (§4.5 top hit).
  final ScrollController _scrollController = ScrollController();
  int _highlightedIndex = 0;
  int _focusGen = 0;
  /// The last track tap, for the Expanded double-click-to-play rule
  /// (§7.1, matching the library Tracks tab's timing window).
  String? _lastTapHitId;
  DateTime? _lastTapAt;
  static const Duration _doubleTapWindow = Duration(milliseconds: 400);

  /// The field-key handler (see [_onHardwareKey]).
  late final bool Function(KeyEvent) _hardwareHandler;

  bool get _titleBarOwnsField =>
      MediaQuery.sizeOf(context).width >= 600 &&
      ref.read(capabilitiesProvider).isDesktop;

  GlobalSearchController get _search => ref.read(searchControllerProvider.notifier);

  @override
  void initState() {
    super.initState();
    _back = ref.read(transientBackProvider);
    _fieldFocusNode.addListener(_onFieldFocusChanged);
    _hardwareHandler = _onHardwareKey;
    HardwareKeyboard.instance.addHandler(_hardwareHandler);
    _fieldController = TextEditingController(
      text: ref.read(searchControllerProvider).query,
    );
    if (widget.showField) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          _fieldFocusNode.requestFocus();
        }
      });
    }
  }

  @override
  void didUpdateWidget(SearchLayout oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.showField && !oldWidget.showField) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          _fieldFocusNode.requestFocus();
        }
      });
    }
  }

  /// The highlighted row follows field focus (§4.5, round-1 important):
  /// while the field has focus the top hit is the highlighted one, so
  /// regaining the field resets the highlight to it.
  void _onFieldFocusChanged() {
    _syncBackLayer();
    if (_fieldFocusNode.hasFocus && _highlightedIndex != 0 && mounted) {
      setState(() => _highlightedIndex = 0);
    }
  }

  /// Search focus is a §2.3 transient layer: system back leaves the field first.
  void _syncBackLayer() {
    if (!mounted) {
      return;
    }
    final TransientBackController back = _back;
    if (_fieldFocusNode.hasFocus) {
      back.register(this, () {
        if (_fieldFocusNode.hasFocus) {
          _fieldFocusNode.unfocus();
        }
        return true;
      });
    } else {
      back.unregister(this);
    }
  }

  @override
  void dispose() {
    _back.unregister(this);
    _fieldFocusNode.removeListener(_onFieldFocusChanged);
    HardwareKeyboard.instance.removeHandler(_hardwareHandler);
    _fieldFocusNode.dispose();
    _fieldController.dispose();
    _scrollController.dispose();
    for (final FocusNode node in _rowFocusNodes.values) {
      node.dispose();
    }
    _rowFocusNodes.clear();
    _menuControllers.clear();
    super.dispose();
  }

  FocusNode _focusNodeFor(SearchHitRef hit) => _rowFocusNodes.putIfAbsent(
    hit.id,
    () => FocusNode(debugLabel: 'search:${hit.id}'),
  );

  ActionMenuController _menuControllerFor(SearchHitRef hit) =>
      _menuControllers.putIfAbsent(hit.id, ActionMenuController.new);

  void _pruneStaleNodes(SearchState next) {
    // A pending first search has no completed results yet: its (empty) hit
    // list must not dispose the nodes the rows are being built with.
    if (next.results == null && !next.isIdle) {
      return;
    }
    final Set<String> live = visibleSearchHits(next).map((SearchHitRef h) => h.id).toSet();
    for (final String id in _rowFocusNodes.keys.toList()) {
      if (!live.contains(id)) _rowFocusNodes.remove(id)?.dispose();
    }
    _menuControllers.removeWhere((String id, _) => !live.contains(id));
  }

  void _focusHit(int flatIndex) {
    final List<SearchHitRef> hits = visibleSearchHits(ref.read(searchControllerProvider));
    if (hits.isEmpty) return;
    final int index = flatIndex.clamp(0, hits.length - 1);
    if (index != _highlightedIndex) setState(() => _highlightedIndex = index);
    final int gen = ++_focusGen;
    revealAndFocusSearchHit(
      node: _focusNodeFor(hits[index]),
      scrollController: _scrollController,
      index: index,
      total: hits.length,
      isCurrent: () => mounted && gen == _focusGen,
    );
  }

  /// Focuses the field wherever it lives (§2.5): the page's own on
  /// compact/touch, the title bar's (via the focus counter) on wide.
  void _requestFieldFocus() {
    if (_titleBarOwnsField) {
      ref.read(searchFocusProvider.notifier).request();
    } else {
      _fieldFocusNode.requestFocus();
    }
  }

  void _openHit(SearchHitRef hit) {
    // Record the query the hit belongs to, not newer pending text typed
    // since the results arrived (round-1 nit).
    final SearchState current = ref.read(searchControllerProvider);
    _search.recordRecent(current.resultsQuery ?? current.query);
    switch (hit.kind) {
      case SearchHitKind.album:
        context.go(LibraryRoutes.album(hit.album!.key));
      case SearchHitKind.artist:
        context.go(LibraryRoutes.artist(hit.artist!.key));
      case SearchHitKind.playlist:
        context.go(
          PlaylistsRoutes.playlist(
            hit.playlist!.id,
            smart: hit.playlist!.smart,
          ),
        );
      case SearchHitKind.track:
        break;
    }
  }

  void _activate(SearchHitRef hit, SearchActivation mode) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    unawaited(
      ref
          .read(searchActivationProvider)
          .activate(
            hit,
            mode,
            confirmations: (
              playsNext: l10n.snackPlaysNext,
              addedToQueue: l10n.snackAddedToQueue,
            ),
          ),
    );
  }

  /// Enter in the field: the modifiers decide play / queue / play-next
  /// (§5.5), read from the hardware state while Enter is down.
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

  /// Field keys while this page's field has focus (UX_SPEC §9.3), via the
  /// shared classifier: composing IME input owns Enter/Esc, modified ↓ is
  /// a text-editing key, first Esc clears (focus stays), Esc on an empty
  /// field leaves it (round-1 coordinator decision).
  bool _onHardwareKey(KeyEvent event) {
    if (!_fieldFocusNode.hasPrimaryFocus || event is! KeyDownEvent) {
      return false;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final SearchFieldKeyAction action = classifySearchFieldKey(
      key: event.logicalKey,
      shift: keyboard.isShiftPressed,
      control: keyboard.isControlPressed,
      alt: keyboard.isAltPressed,
      composing: searchFieldIsComposing(_fieldController.value),
    );
    switch (action) {
      case SearchFieldKeyAction.ignore:
        return false;
      case SearchFieldKeyAction.moveIntoResults:
        if (visibleSearchHits(ref.read(searchControllerProvider)).isEmpty) {
          return false;
        }
        _focusHit(_highlightedIndex);
        return true;
      case SearchFieldKeyAction.escape:
        if (_fieldController.text.isEmpty) {
          _fieldFocusNode.unfocus();
        } else {
          _search.setQuery('');
          _fieldController.clear();
        }
        return true;
      case SearchFieldKeyAction.activateTopHit:
        _activateTopHit();
        return true;
    }
  }

  /// Row traversal (§9.3): arrows move between visible hits across groups,
  /// Home/End jump, ↑ on the first row goes back to the field, Alt+Enter
  /// opens. Plain Enter variants are the rows' own keys.
  Widget _wrapRow(SearchHitRef hit, int flatIndex, Widget child) {
    return Focus(
      // Traversal plumbing only: the row's own node keeps the Tab stop.
      skipTraversal: true,
      onKeyEvent: (FocusNode node, KeyEvent event) {
        if (event is! KeyDownEvent) {
          return KeyEventResult.ignored;
        }
        final int count = visibleSearchHits(ref.read(searchControllerProvider))
            .length;
        if (count == 0) {
          return KeyEventResult.ignored;
        }
        switch (event.logicalKey) {
          case LogicalKeyboardKey.arrowDown:
            _focusHit(flatIndex + 1);
            return KeyEventResult.handled;
          case LogicalKeyboardKey.arrowUp:
            if (flatIndex == 0) {
              _requestFieldFocus();
            } else {
              _focusHit(flatIndex - 1);
            }
            return KeyEventResult.handled;
          case LogicalKeyboardKey.home:
            _focusHit(0);
            return KeyEventResult.handled;
          case LogicalKeyboardKey.end:
            _focusHit(count - 1);
            return KeyEventResult.handled;
          case LogicalKeyboardKey.enter || LogicalKeyboardKey.numpadEnter:
            if (HardwareKeyboard.instance.isAltPressed &&
                hit.kind != SearchHitKind.track) {
              _openHit(hit);
              return KeyEventResult.handled;
            }
            return KeyEventResult.ignored;
          default:
            return KeyEventResult.ignored;
        }
      },
      child: child,
    );
  }

  /// Track single-click (§7.1, round-1 important): on Compact a tap plays
  /// the result list from the track (§4.5), and Medium on touch behaves
  /// like Compact (§2.5, round-2 important); on Expanded (and Medium on
  /// desktop) a tap selects the row and a fast second tap plays it, like
  /// the library Tracks tab.
  void _onTrackTap(SearchHitRef hit, int flatIndex) {
    final bool tapPlays =
        MediaQuery.sizeOf(context).width < 600 ||
        !ref.read(capabilitiesProvider).isDesktop;
    if (tapPlays) {
      _activate(hit, SearchActivation.play);
      return;
    }
    final DateTime now = DateTime.now();
    final bool isDoubleTap =
        _lastTapHitId == hit.id &&
        _lastTapAt != null &&
        now.difference(_lastTapAt!) < _doubleTapWindow;
    _lastTapHitId = hit.id;
    _lastTapAt = now;
    if (isDoubleTap) {
      _activate(hit, SearchActivation.play);
    } else {
      _focusHit(flatIndex);
    }
  }

  Widget _section(SearchState state) => SearchResultsSection(
    state: state,
    scrollController: _scrollController,
    highlightedIndex: _highlightedIndex,
    focusNodeFor: _focusNodeFor,
    menuControllerFor: _menuControllerFor,
    wrapRow: _wrapRow,
    onActivate: _activate,
    onOpen: _openHit,
    onGoToArtist: (String artistKey) {
      final SearchState current = ref.read(searchControllerProvider);
      _search.recordRecent(current.resultsQuery ?? current.query);
      context.go(LibraryRoutes.artist(artistKey));
    },
    onTrackTap: _onTrackTap,
    onRetry: () => unawaited(_search.retry()),
    onFilterSelected: _search.setFilter,
    onToggleGroup: _search.toggleGroup,
    onRecentSelected: (String recent) {
      _search.setQuery(recent);
      _requestFieldFocus();
    },
    onRecentRemoved: _search.removeRecent,
    onRecentsCleared: _search.clearRecents,
  );

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SearchState state = ref.watch(searchControllerProvider);
    ref.listen<int>(searchFocusProvider, (int? previous, int next) {
      if (next == previous) {
        return;
      }
      // A focus request means the field is (back) in charge (§4.5): the
      // top hit is the highlighted row again (round-1 important).
      if (_highlightedIndex != 0) {
        setState(() => _highlightedIndex = 0);
      }
      if (widget.showField) {
        _fieldFocusNode.requestFocus();
      }
    });
    ref.listen<int>(searchResultsFocusProvider, (int? previous, int next) {
      if (next != previous) {
        _focusHit(_highlightedIndex);
      }
    });
    ref.listen<SearchState>(searchControllerProvider, (
      SearchState? previous,
      SearchState next,
    ) {
      if (next.query != _fieldController.text) {
        _fieldController.value = TextEditingValue(
          text: next.query,
          selection: TextSelection.collapsed(offset: next.query.length),
        );
      }
      if ((previous?.trimmedQuery != next.trimmedQuery ||
              previous?.filter != next.filter) &&
          _highlightedIndex != 0) {
        setState(() => _highlightedIndex = 0);
      }
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          _pruneStaleNodes(next);
        }
      });
    });
    final double width = MediaQuery.sizeOf(context).width;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (widget.showField) ...<Widget>[
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
            child: Text(
              l10n.navSearch,
              style: Theme.of(context).textTheme.titleLarge
                  ?.copyWith(fontWeight: FontWeight.w700),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
            child: SearchField(
              controller: _fieldController,
              focusNode: _fieldFocusNode,
              hintText: l10n.searchCompactHint,
              closeTooltip: MaterialLocalizations.of(context)
                  .closeButtonTooltip,
              onChanged: _search.setQuery,
              onSubmitted: (String _) => _activateTopHit(),
              onClear: () {
                _fieldController.clear();
                _search.setQuery('');
              },
            ),
          ),
        ],
        Expanded(child: _section(state)),
        if (width >= 600)
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 8, 24, 12),
            child: Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 1120),
                child: SizedBox(
                  width: double.infinity,
                  child: Text(
                    l10n.searchKeyboardHint(
                      TrackActions.play.shortcut ?? 'Enter',
                      TrackActions.addToQueue.shortcut ?? 'Shift+Enter',
                      searchMoveDownShortcut,
                    ),
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: Theme.of(context).colorScheme.onSurfaceVariant,
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
