/// The library tabs' shared toolbar (UX_SPEC §4.2): filter field, chip row,
/// sort dropdown with direction button, grid/list toggle and Play/Shuffle.
///
/// Dumb by construction (§3.8 Dart rule 2): every value arrives as a parameter
/// and every change leaves through a callback into the section's notifier.
/// Official `material_ui` components only — `TextField`, `FilterChip`,
/// `DropdownMenu`, `SegmentedButton` — with no restyling beyond theme tokens.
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
class LibraryToolbar extends StatelessWidget {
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
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final LibrarySortField field = _fieldForSort(sort);
    final bool descending = _isDescending(sort);
    final bool hasFilterText = filterController.text.trim().isNotEmpty;

    Widget filterField() => TextField(
      controller: filterController,
      decoration: InputDecoration(
        hintText: filterHint,
        isDense: true,
        border: const OutlineInputBorder(),
        suffixIcon: hasFilterText
            ? IconButton(
                icon: const Icon(AzuroseIcons.close),
                tooltip: l10n.libraryClearFilter,
                onPressed: onClearFilter,
              )
            : null,
      ),
      onChanged: onFilterChanged,
    );

    Widget chip(LibraryToolbarChip chip) => FilterChip(
      label: Text(_chipLabel(l10n, chip)),
      selected: chipStates[chip] ?? false,
      onSelected: (bool selected) => onChipChanged?.call(chip, selected),
    );

    List<Widget> sortRow(double? dropdownWidth) => <Widget>[
      DropdownMenu<LibrarySortField>(
        width: dropdownWidth,
        initialSelection: field,
        dropdownMenuEntries: <DropdownMenuEntry<LibrarySortField>>[
          for (final LibrarySortField entry in LibrarySortField.values)
            DropdownMenuEntry<LibrarySortField>(
              value: entry,
              label: _fieldLabel(l10n, entry),
            ),
        ],
        onSelected: (LibrarySortField? selected) {
          if (selected != null) {
            onSortChanged(_sortForField(selected, descending: descending));
          }
        },
      ),
      IconButton(
        icon: const Icon(AzuroseIcons.sort),
        tooltip: descending
            ? l10n.librarySortDescending
            : l10n.librarySortAscending,
        onPressed: () =>
            onSortChanged(_sortForField(field, descending: !descending)),
      ),
      if (showViewToggle)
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
          selected: <LibraryViewMode>{viewMode},
          onSelectionChanged: (Set<LibraryViewMode> selected) {
            if (selected.isNotEmpty) {
              onViewModeChanged?.call(selected.first);
            }
          },
        ),
      if (showPlayButtons) ...<Widget>[
        Tooltip(
          message: playTooltip,
          child: FilledButton.icon(
            onPressed: playEnabled ? onPlay : null,
            icon: const Icon(AzuroseIcons.playArrow),
            label: Text(l10n.playerPlay),
          ),
        ),
        Tooltip(
          message: shuffleTooltip,
          child: FilledButton.tonalIcon(
            onPressed: playEnabled ? onShuffle : null,
            icon: const Icon(AzuroseIcons.shuffle),
            label: Text(l10n.playerShuffle),
          ),
        ),
      ],
    ];

    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double horizontal = constraints.maxWidth >= 600 ? 24 : 16;
        final bool compact = constraints.maxWidth < 600;
        if (compact) {
          final double contentWidth = constraints.maxWidth - horizontal * 2;
          // At 200% text scale the wrapped controls can consume the whole
          // viewport (360 dp @ 2x, Vietnamese); scroll the controls instead.
          final bool largeText = MediaQuery.textScalerOf(context).scale(14) > 21;
          final double scaledSortWidth = (contentWidth * 0.72) < 240.0
              ? contentWidth * 0.72
              : 240.0;
          final List<Widget> controls = sortRow(
            largeText ? scaledSortWidth : null,
          );
          return Padding(
            padding: EdgeInsets.fromLTRB(horizontal, 12, horizontal, 8),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                filterField(),
                if (showChips) ...<Widget>[
                  const SizedBox(height: 8),
                  SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    child: Row(
                      children: <Widget>[
                        for (final LibraryToolbarChip chipValue
                            in LibraryToolbarChip.values)
                          Padding(
                            padding: const EdgeInsets.only(right: 8),
                            child: chip(chipValue),
                          ),
                      ],
                    ),
                  ),
                ],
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
            ),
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
                  SizedBox(width: 280, child: filterField()),
                  if (showChips)
                    for (final LibraryToolbarChip chipValue
                        in LibraryToolbarChip.values)
                      chip(chipValue),
                ],
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: sortRow(null),
              ),
            ],
          ),
        );
      },
    );
  }
}
