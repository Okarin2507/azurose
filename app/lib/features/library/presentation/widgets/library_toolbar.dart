/// The library tabs' shared toolbar (UX_SPEC §4.2): filter field, chip row,
/// sort dropdown with direction button, grid/list toggle and Play/Shuffle.
///
/// Dumb by construction (§3.8 Dart rule 2): every value arrives as a parameter
/// and every change leaves through a callback into the section's notifier.
/// Official `material_ui` components only — `TextField`, `FilterChip`,
/// `DropdownMenu`, `SegmentedButton` — with no restyling beyond theme tokens.
///
/// Wide windows (≥ 600 dp) show every control as before. Compact phones
/// (WP6.10, D-32) keep a single ~48 dp filter/play row so four or more album
/// covers appear on the first screen; chips, sort, direction, view and
/// Shuffle expand in place from the tune button, with a badge dot while any
/// chip is active.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// One of the five filter chips (UX-D10, UX_SPEC §5.5).
enum LibraryToolbarChip { favorites, hiRes, lossless, dsd, recentlyAdded }

/// The Albums tab's view mode (UX_SPEC §4.2).
enum LibraryViewMode { grid, list }

/// The six sort fields; direction is a separate button (UX_SPEC §4.2).
enum LibrarySortField { dateAdded, name, artist, year, lastPlayed, playCount }

LibrarySort _sortForField(LibrarySortField field, {required bool descending}) =>
    switch ((field, descending)) {
      (LibrarySortField.dateAdded, true) => LibrarySort.addedDesc,
      (LibrarySortField.dateAdded, false) => LibrarySort.addedAsc,
      (LibrarySortField.name, true) => LibrarySort.nameDesc,
      (LibrarySortField.name, false) => LibrarySort.nameAsc,
      (LibrarySortField.artist, true) => LibrarySort.artistDesc,
      (LibrarySortField.artist, false) => LibrarySort.artistAsc,
      (LibrarySortField.year, true) => LibrarySort.yearDesc,
      (LibrarySortField.year, false) => LibrarySort.yearAsc,
      (LibrarySortField.lastPlayed, true) => LibrarySort.playedDesc,
      (LibrarySortField.lastPlayed, false) => LibrarySort.playedAsc,
      (LibrarySortField.playCount, true) => LibrarySort.playsDesc,
      (LibrarySortField.playCount, false) => LibrarySort.playsAsc,
    };

LibrarySortField _fieldForSort(LibrarySort sort) => switch (sort) {
  LibrarySort.addedDesc || LibrarySort.addedAsc => LibrarySortField.dateAdded,
  LibrarySort.nameAsc || LibrarySort.nameDesc => LibrarySortField.name,
  LibrarySort.artistAsc || LibrarySort.artistDesc => LibrarySortField.artist,
  LibrarySort.yearDesc || LibrarySort.yearAsc => LibrarySortField.year,
  LibrarySort.playedDesc ||
  LibrarySort.playedAsc => LibrarySortField.lastPlayed,
  LibrarySort.playsDesc || LibrarySort.playsAsc => LibrarySortField.playCount,
};

bool _isDescending(LibrarySort sort) => switch (sort) {
  LibrarySort.addedDesc ||
  LibrarySort.nameDesc ||
  LibrarySort.artistDesc ||
  LibrarySort.yearDesc ||
  LibrarySort.playedDesc ||
  LibrarySort.playsDesc => true,
  _ => false,
};

String _fieldLabel(AppLocalizations l10n, LibrarySortField field) =>
    switch (field) {
      LibrarySortField.dateAdded => l10n.librarySortDateAdded,
      LibrarySortField.name => l10n.librarySortName,
      LibrarySortField.artist => l10n.librarySortArtist,
      LibrarySortField.year => l10n.librarySortYear,
      LibrarySortField.lastPlayed => l10n.librarySortLastPlayed,
      LibrarySortField.playCount => l10n.librarySortPlayCount,
    };

String _chipLabel(AppLocalizations l10n, LibraryToolbarChip chip) =>
    switch (chip) {
      LibraryToolbarChip.favorites => l10n.libraryFilterFavorites,
      LibraryToolbarChip.hiRes => l10n.libraryFilterHiRes,
      LibraryToolbarChip.lossless => l10n.libraryFilterLossless,
      LibraryToolbarChip.dsd => l10n.libraryFilterDsd,
      LibraryToolbarChip.recentlyAdded => l10n.libraryFilterRecentlyAdded,
    };

/// The filter / chips / sort / view / Play-Shuffle row block of a library tab.
class LibraryToolbar extends StatefulWidget {
  const LibraryToolbar({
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

  /// Whether the five UX-D10 chips show (Albums and Tracks tabs only).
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
  State<LibraryToolbar> createState() => _LibraryToolbarState();
}

class _LibraryToolbarState extends State<LibraryToolbar> {
  bool _expanded = false;
  bool _hasFilterText = false;

  @override
  void initState() {
    super.initState();
    _hasFilterText = widget.filterController.text.trim().isNotEmpty;
    widget.filterController.addListener(_onFilterTextChanged);
  }

  @override
  void didUpdateWidget(covariant LibraryToolbar oldWidget) {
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

  Widget _filterField(
    BuildContext context,
    AppLocalizations l10n,
    bool hasFilterText,
  ) => TextField(
    controller: widget.filterController,
    decoration: InputDecoration(
      hintText: widget.filterHint,
      isDense: true,
      // WP-UI-0's filled rounded InputDecorationTheme supplies the surface;
      // no OutlineInputBorder here, so the field stays sleek and tonal.
      prefixIcon: const Icon(AzuroseIcons.search, size: 18),
      prefixIconConstraints: const BoxConstraints(minWidth: 36, minHeight: 36),
      suffixIcon: hasFilterText
          ? IconButton(
              icon: const Icon(AzuroseIcons.close),
              tooltip: l10n.libraryClearFilter,
              onPressed: widget.onClearFilter,
            )
          : null,
    ),
    onChanged: widget.onFilterChanged,
  );

  Widget _chip(AppLocalizations l10n, LibraryToolbarChip chip) => FilterChip(
    label: Text(_chipLabel(l10n, chip)),
    selected: widget.chipStates[chip] ?? false,
    onSelected: (bool selected) => widget.onChipChanged?.call(chip, selected),
  );

  List<Widget> _sortControls(
    BuildContext context,
    AppLocalizations l10n,
    double? dropdownWidth, {
    bool showPlayButton = true,
  }) {
    final LibrarySortField field = _fieldForSort(widget.sort);
    final bool descending = _isDescending(widget.sort);
    return <Widget>[
      DropdownMenu<LibrarySortField>(
        width: dropdownWidth,
        initialSelection: field,
        // Use the theme's filled, rounded, borderless field decoration so the
        // sort control matches the filter field instead of drawing a raw box.
        inputDecorationTheme: Theme.of(context).inputDecorationTheme,
        dropdownMenuEntries: <DropdownMenuEntry<LibrarySortField>>[
          for (final LibrarySortField entry in LibrarySortField.values)
            DropdownMenuEntry<LibrarySortField>(
              value: entry,
              label: _fieldLabel(l10n, entry),
            ),
        ],
        onSelected: (LibrarySortField? selected) {
          if (selected != null) {
            widget.onSortChanged(
              _sortForField(selected, descending: descending),
            );
          }
        },
      ),
      IconButton(
        icon: const Icon(AzuroseIcons.sort),
        tooltip: descending
            ? l10n.librarySortDescending
            : l10n.librarySortAscending,
        onPressed: () =>
            widget.onSortChanged(_sortForField(field, descending: !descending)),
      ),
      if (widget.showViewToggle)
        SegmentedButton<LibraryViewMode>(
          segments: <ButtonSegment<LibraryViewMode>>[
            ButtonSegment<LibraryViewMode>(
              value: LibraryViewMode.grid,
              label: Text(l10n.libraryViewGrid),
            ),
            ButtonSegment<LibraryViewMode>(
              value: LibraryViewMode.list,
              label: Text(l10n.libraryViewList),
            ),
          ],
          selected: <LibraryViewMode>{widget.viewMode},
          onSelectionChanged: (Set<LibraryViewMode> selected) {
            if (selected.isNotEmpty) {
              widget.onViewModeChanged?.call(selected.first);
            }
          },
        ),
      if (widget.showPlayButtons) ...<Widget>[
        if (showPlayButton)
          Tooltip(
            message: widget.playTooltip,
            child: FilledButton.icon(
              onPressed: widget.playEnabled ? widget.onPlay : null,
              icon: const Icon(AzuroseIcons.playArrow),
              label: Text(l10n.playerPlay),
            ),
          ),
        Tooltip(
          message: widget.shuffleTooltip,
          child: FilledButton.tonalIcon(
            onPressed: widget.playEnabled ? widget.onShuffle : null,
            icon: const Icon(AzuroseIcons.shuffle),
            label: Text(l10n.playerShuffle),
          ),
        ),
      ],
    ];
  }

  Widget _chipStrip(
    BuildContext context,
    AppLocalizations l10n, {
    double top = 8,
  }) => Padding(
    padding: EdgeInsets.only(top: top),
    child: SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: <Widget>[
          for (final LibraryToolbarChip chipValue in LibraryToolbarChip.values)
            Padding(
              padding: const EdgeInsets.only(right: 8),
              child: _chip(l10n, chipValue),
            ),
        ],
      ),
    ),
  );

  Widget _compact(
    BuildContext context,
    AppLocalizations l10n,
    double maxWidth,
    double horizontal, {
    required bool hasFilterText,
  }) {
    final bool anyChipActive = widget.chipStates.values.any((bool v) => v);
    final double contentWidth = (maxWidth - horizontal * 2).clamp(
      0.0,
      double.infinity,
    );
    // At 200 % text scale the wrapped controls can consume the whole viewport
    // (360 dp @ 2x, Vietnamese); scroll the expanded controls instead.
    final bool largeText = MediaQuery.textScalerOf(context).scale(14) > 21;
    final double scaledSortWidth = (contentWidth * 0.72) < 240.0
        ? contentWidth * 0.72
        : 240.0;
    final List<Widget> controls = _sortControls(
      context,
      l10n,
      largeText ? scaledSortWidth : null,
      showPlayButton: false,
    );
    return Padding(
      padding: EdgeInsets.fromLTRB(horizontal, 6, horizontal, 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Row(
            children: <Widget>[
              Expanded(child: _filterField(context, l10n, hasFilterText)),
              const SizedBox(width: 4),
              IconButton(
                tooltip: _expanded
                    ? l10n.commonClose
                    : l10n.libraryFiltersSortTooltip,
                isSelected: _expanded,
                icon: Badge(
                  isLabelVisible: anyChipActive,
                  smallSize: 8,
                  child: const Icon(AzuroseIcons.tune),
                ),
                selectedIcon: const Icon(AzuroseIcons.close),
                onPressed: () => setState(() => _expanded = !_expanded),
              ),
              if (widget.showPlayButtons)
                IconButton.filled(
                  tooltip: widget.playTooltip,
                  icon: const Icon(AzuroseIcons.playArrow),
                  onPressed: widget.playEnabled ? widget.onPlay : null,
                ),
            ],
          ),
          if (_expanded) ...<Widget>[
            if (widget.showChips) _chipStrip(context, l10n),
            const SizedBox(height: 8),
            if (largeText)
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(spacing: 8, children: controls),
              )
            else
              Wrap(
                spacing: 8,
                runSpacing: 8,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: controls,
              ),
          ],
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool hasFilterText = widget.filterController.text.trim().isNotEmpty;
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final bool compact = constraints.maxWidth < 600;
        final double horizontal = compact ? 16 : 24;
        if (compact) {
          return _compact(
            context,
            l10n,
            constraints.maxWidth,
            horizontal,
            hasFilterText: hasFilterText,
          );
        }
        return Padding(
          padding: EdgeInsets.fromLTRB(horizontal, 12, horizontal, 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Wrap(
                spacing: 8,
                runSpacing: 8,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: <Widget>[
                  SizedBox(
                    width: 280,
                    child: _filterField(context, l10n, hasFilterText),
                  ),
                  if (widget.showChips)
                    for (final LibraryToolbarChip chipValue
                        in LibraryToolbarChip.values)
                      _chip(l10n, chipValue),
                ],
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: _sortControls(context, l10n, null),
              ),
            ],
          ),
        );
      },
    );
  }
}
