/// The desktop Library header (D-33, WP5.22), aligned to the legacy iced 1.0
/// `browse.rs` header: one crisp row with Play + Shuffle on the left and
/// `Sort: <field>` + direction on the right. The filter field, the five
/// UX-D10 chips and the Grid / List toggle live in a collapsible row revealed
/// by the tune button (with a badge dot while any filter is active).
///
/// Dumb (§3.8 Dart rule 2): every value arrives as a parameter and every
/// change leaves through a callback. Official `material_ui` components only.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/presentation/widgets/desktop_library_filter_panel.dart';
import 'package:azurose/features/library/presentation/widgets/library_header_fields.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// M3 Expressive emphasized-decelerate easing for the collapsible sub-panel.
const Curve _panelCurve = Cubic(0.05, 0.7, 0.1, 1.0);

/// The desktop single-row library header with a collapsible filter panel.
class DesktopLibraryHeader extends StatefulWidget {
  const DesktopLibraryHeader({
    required this.filterController,
    required this.filterHint,
    required this.onFilterChanged,
    required this.onClearFilter,
    required this.sort,
    required this.onSortChanged,
    this.showChips = false,
    this.chipStates = const <LibraryToolbarChip, bool>{},
    this.onChipChanged,
    this.showViewToggle = false,
    this.viewMode = LibraryViewMode.grid,
    this.onViewModeChanged,
    this.showPlayButtons = false,
    this.playEnabled = false,
    this.playTooltip = '',
    this.shuffleTooltip = '',
    this.onPlay,
    this.onShuffle,
    super.key,
  });
  final TextEditingController filterController;
  final String filterHint;
  final ValueChanged<String> onFilterChanged;
  final VoidCallback onClearFilter;
  final LibrarySort sort;
  final ValueChanged<LibrarySort> onSortChanged;
  final bool showChips;
  final Map<LibraryToolbarChip, bool> chipStates;
  final void Function(LibraryToolbarChip chip, bool selected)? onChipChanged;
  final bool showViewToggle;
  final LibraryViewMode viewMode;
  final ValueChanged<LibraryViewMode>? onViewModeChanged;
  final bool showPlayButtons;
  final bool playEnabled;
  final String playTooltip;
  final String shuffleTooltip;
  final VoidCallback? onPlay;
  final VoidCallback? onShuffle;

  @override
  State<DesktopLibraryHeader> createState() => _DesktopLibraryHeaderState();
}

class _DesktopLibraryHeaderState extends State<DesktopLibraryHeader> {
  bool _expanded = false;

  /// Keeps the panel mounted while its collapse animation plays, then drops
  /// it from the tree so collapsed fields are never focusable or found.
  bool _panelMounted = false;
  bool _hasFilterText = false;

  @override
  void initState() {
    super.initState();
    _hasFilterText = widget.filterController.text.trim().isNotEmpty;
    _expanded =
        _hasFilterText ||
        widget.chipStates.values.any((bool selected) => selected);
    _panelMounted = _expanded;
    widget.filterController.addListener(_onFilterTextChanged);
  }

  @override
  void didUpdateWidget(covariant DesktopLibraryHeader oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.filterController != widget.filterController) {
      oldWidget.filterController.removeListener(_onFilterTextChanged);
      _hasFilterText = widget.filterController.text.trim().isNotEmpty;
      widget.filterController.addListener(_onFilterTextChanged);
    }
  }

  @override
  void dispose() {
    widget.filterController.removeListener(_onFilterTextChanged);
    super.dispose();
  }

  void _onFilterTextChanged() {
    final bool hasText = widget.filterController.text.trim().isNotEmpty;
    if (mounted && hasText != _hasFilterText) {
      setState(() => _hasFilterText = hasText);
    }
  }

  void _togglePanel() {
    final bool reduceMotion = MediaQuery.disableAnimationsOf(context);
    setState(() {
      _expanded = !_expanded;
      if (_expanded || reduceMotion) {
        _panelMounted = _expanded;
      }
    });
  }

  void _onRevealEnd() {
    if (!mounted || _expanded || !_panelMounted) {
      return;
    }
    setState(() => _panelMounted = false);
  }

  Widget _sortControl(AppLocalizations l10n) {
    final LibrarySortField field = libraryFieldForSort(widget.sort);
    final bool descending = isLibrarySortDescending(widget.sort);
    return MenuAnchor(
      menuChildren: <Widget>[
        for (final LibrarySortField entry in LibrarySortField.values)
          MenuItemButton(
            leadingIcon: Icon(
              entry == field ? AzuroseIcons.check : AzuroseIcons.sort,
              size: 18,
            ),
            onPressed: () => widget.onSortChanged(
              librarySortForField(entry, descending: descending),
            ),
            child: Text(librarySortFieldLabel(l10n, entry)),
          ),
      ],
      builder: (BuildContext context, MenuController controller, Widget? _) =>
          FilledButton.tonalIcon(
            onPressed: () =>
                controller.isOpen ? controller.close() : controller.open(),
            icon: const Icon(AzuroseIcons.sort, size: 18),
            label: Text(l10n.librarySortBy(librarySortFieldLabel(l10n, field))),
            style: FilledButton.styleFrom(
              minimumSize: const Size(0, 40),
              padding: const EdgeInsets.symmetric(horizontal: 14),
            ),
          ),
    );
  }

  Widget _directionButton(BuildContext context, AppLocalizations l10n) {
    final LibrarySortField field = libraryFieldForSort(widget.sort);
    final bool descending = isLibrarySortDescending(widget.sort);
    final bool reduceMotion = MediaQuery.disableAnimationsOf(context);
    return Tooltip(
      message: descending
          ? l10n.librarySortDescending
          : l10n.librarySortAscending,
      child: IconButton(
        onPressed: () => widget.onSortChanged(
          librarySortForField(field, descending: !descending),
        ),
        style: IconButton.styleFrom(
          minimumSize: const Size(40, 40),
          maximumSize: const Size(40, 40),
          padding: EdgeInsets.zero,
        ),
        icon: AnimatedRotation(
          turns: descending ? 0 : 0.5,
          duration: reduceMotion
              ? Duration.zero
              : const Duration(milliseconds: 220),
          curve: _panelCurve,
          child: const Icon(AzuroseIcons.keyboardArrowDown),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool reduceMotion = MediaQuery.disableAnimationsOf(context);
    final Duration revealDuration = reduceMotion
        ? Duration.zero
        : const Duration(milliseconds: 320);
    final Curve revealCurve = reduceMotion ? Curves.linear : _panelCurve;
    final bool anyChipActive = widget.chipStates.values.any((bool v) => v);
    final bool hasActiveFilter =
        widget.filterController.text.trim().isNotEmpty || anyChipActive;
    final Widget panel = _panelMounted
        ? Align(
            alignment: Alignment.topCenter,
            heightFactor: _expanded ? 1 : 0,
            child: ExcludeFocus(
              excluding: !_expanded,
              child: IgnorePointer(
                ignoring: !_expanded,
                child: DesktopLibraryFilterPanel(
                  filterController: widget.filterController,
                  filterHint: widget.filterHint,
                  onFilterChanged: widget.onFilterChanged,
                  onClearFilter: widget.onClearFilter,
                  showChips: widget.showChips,
                  chipStates: widget.chipStates,
                  onChipChanged: widget.onChipChanged,
                  showViewToggle: widget.showViewToggle,
                  viewMode: widget.viewMode,
                  onViewModeChanged: widget.onViewModeChanged,
                ),
              ),
            ),
          )
        : const SizedBox(width: double.infinity);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 10),
      child: LayoutBuilder(
        builder: (BuildContext context, BoxConstraints constraints) {
          final bool compactHeader = constraints.maxWidth < 720;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 40),
                child: Row(
                  children: <Widget>[
                    if (widget.showPlayButtons) ...<Widget>[
                      if (compactHeader) ...<Widget>[
                        IconButton.filled(
                          tooltip: widget.playTooltip,
                          onPressed: widget.playEnabled ? widget.onPlay : null,
                          icon: const Icon(AzuroseIcons.playArrow),
                        ),
                        const SizedBox(width: 4),
                        IconButton.filledTonal(
                          tooltip: widget.shuffleTooltip,
                          onPressed: widget.playEnabled
                              ? widget.onShuffle
                              : null,
                          icon: const Icon(AzuroseIcons.shuffle),
                        ),
                      ] else ...<Widget>[
                        Tooltip(
                          message: widget.playTooltip,
                          child: FilledButton.icon(
                            onPressed: widget.playEnabled
                                ? widget.onPlay
                                : null,
                            icon: const Icon(AzuroseIcons.playArrow),
                            label: Text(l10n.playerPlay),
                          ),
                        ),
                        const SizedBox(width: 10),
                        Tooltip(
                          message: widget.shuffleTooltip,
                          child: FilledButton.tonalIcon(
                            onPressed: widget.playEnabled
                                ? widget.onShuffle
                                : null,
                            icon: const Icon(AzuroseIcons.shuffle),
                            label: Text(l10n.playerShuffle),
                          ),
                        ),
                      ],
                      const SizedBox(width: 10),
                    ],
                    IconButton(
                      tooltip: l10n.libraryFiltersSortTooltip,
                      isSelected: _expanded,
                      onPressed: _togglePanel,
                      icon: Badge(
                        isLabelVisible: hasActiveFilter,
                        smallSize: 8,
                        child: const Icon(AzuroseIcons.tune),
                      ),
                      selectedIcon: Badge(
                        isLabelVisible: hasActiveFilter,
                        smallSize: 8,
                        child: const Icon(AzuroseIcons.close),
                      ),
                    ),
                    Expanded(
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.end,
                        children: <Widget>[
                          Flexible(
                            child: FittedBox(
                              fit: BoxFit.scaleDown,
                              child: _sortControl(l10n),
                            ),
                          ),
                          const SizedBox(width: 8),
                          _directionButton(context, l10n),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              if (reduceMotion)
                panel
              else
                AnimatedSize(
                  alignment: Alignment.topCenter,
                  duration: revealDuration,
                  curve: revealCurve,
                  clipBehavior: Clip.hardEdge,
                  child: AnimatedOpacity(
                    opacity: _expanded ? 1 : 0,
                    duration: revealDuration,
                    curve: revealCurve,
                    onEnd: _onRevealEnd,
                    child: panel,
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}
