/// The collapsible filter / chips / view panel under the desktop Library
/// header (D-33, WP5.22). Dumb: values in, callbacks out.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/presentation/widgets/library_header_fields.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Filter field, five UX-D10 chips and the Grid / List toggle.
class DesktopLibraryFilterPanel extends StatelessWidget {
  const DesktopLibraryFilterPanel({
    required this.filterController,
    required this.filterHint,
    required this.onFilterChanged,
    required this.onClearFilter,
    this.showChips = false,
    this.chipStates = const <LibraryToolbarChip, bool>{},
    this.onChipChanged,
    this.showViewToggle = false,
    this.viewMode = LibraryViewMode.grid,
    this.onViewModeChanged,
    super.key,
  });

  final TextEditingController filterController;
  final String filterHint;
  final ValueChanged<String> onFilterChanged;
  final VoidCallback onClearFilter;
  final bool showChips;
  final Map<LibraryToolbarChip, bool> chipStates;
  final void Function(LibraryToolbarChip chip, bool selected)? onChipChanged;
  final bool showViewToggle;
  final LibraryViewMode viewMode;
  final ValueChanged<LibraryViewMode>? onViewModeChanged;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool hasFilterText = filterController.text.trim().isNotEmpty;
    return Padding(
      padding: const EdgeInsets.only(top: 8),
      child: Wrap(
        spacing: 8,
        runSpacing: 8,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: <Widget>[
          SizedBox(
            width: 300,
            child: TextField(
              controller: filterController,
              decoration: InputDecoration(
                hintText: filterHint,
                isDense: true,
                prefixIcon: const Icon(AzuroseIcons.search, size: 18),
                prefixIconConstraints: const BoxConstraints(
                  minWidth: 36,
                  minHeight: 36,
                ),
                suffixIcon: hasFilterText
                    ? IconButton(
                        icon: const Icon(AzuroseIcons.close),
                        tooltip: l10n.libraryClearFilter,
                        onPressed: onClearFilter,
                      )
                    : null,
              ),
              onChanged: onFilterChanged,
            ),
          ),
          if (showChips)
            for (final LibraryToolbarChip chip in LibraryToolbarChip.values)
              FilterChip(
                label: Text(libraryChipLabel(l10n, chip)),
                selected: chipStates[chip] ?? false,
                onSelected: (bool selected) =>
                    onChipChanged?.call(chip, selected),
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
        ],
      ),
    );
  }
}
