/// The desktop Library header (D-33, WP5.22): one crisp row with optional
/// Play / Shuffle on the left (Albums hides Play and keeps Shuffle) and
/// `Sort: <field>` + direction on the right. Per owner direction, the filter
/// button/panel is omitted across all desktop library tabs (global search lives
/// in the top bar).
///
/// Dumb (§3.8 Dart rule 2): every value arrives as a parameter and every
/// change leaves through a callback. Official `material_ui` components only.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/presentation/widgets/library_header_fields.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:material_ui/material_ui.dart';

/// The desktop single-row library header (actions left, sort controls right).
class DesktopLibraryHeader extends StatelessWidget {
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
    this.showPlayButton = true,
    this.showShuffleButton = true,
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
  final bool showPlayButton;
  final bool showShuffleButton;
  final bool playEnabled;
  final String playTooltip;
  final String shuffleTooltip;
  final VoidCallback? onPlay;
  final VoidCallback? onShuffle;

  Widget _sortControl(AppLocalizations l10n) {
    final LibrarySortField field = libraryFieldForSort(sort);
    final bool descending = isLibrarySortDescending(sort);
    final String label = l10n.librarySortBy(librarySortFieldLabel(l10n, field));
    return ActionMenuButton(
      tooltip: label,
      sectionsBuilder: () => <UiMenuSection>[
        UiMenuSection(
          actions: <UiMenuAction>[
            for (final LibrarySortField entry in LibrarySortField.values)
              UiMenuAction(
                label: librarySortFieldLabel(l10n, entry),
                selected: entry == field,
                onSelected: () => onSortChanged(
                  librarySortForField(entry, descending: descending),
                ),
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
          ) => FilledButton.tonalIcon(
            focusNode: focusNode,
            onPressed: onToggle,
            icon: const Icon(AzuroseIcons.sort, size: 18),
            label: Text(label),
            style: FilledButton.styleFrom(
              minimumSize: const Size(0, 40),
              padding: const EdgeInsets.symmetric(horizontal: 14),
            ),
          ),
    );
  }

  String _directionLabel(
    AppLocalizations l10n,
    LibrarySortField field,
    bool descending,
  ) => switch (field) {
    LibrarySortField.name || LibrarySortField.artist =>
      descending ? l10n.librarySortOrderZA : l10n.librarySortOrderAZ,
    LibrarySortField.dateAdded ||
    LibrarySortField.year ||
    LibrarySortField.lastPlayed =>
      descending ? l10n.librarySortOrderNewest : l10n.librarySortOrderOldest,
    LibrarySortField.playCount =>
      descending ? l10n.librarySortOrderMost : l10n.librarySortOrderFewest,
  };

  Widget _directionButton(BuildContext context, AppLocalizations l10n) {
    final LibrarySortField field = libraryFieldForSort(sort);
    final bool descending = isLibrarySortDescending(sort);
    final AzuroseMotion motion = AzuroseMotion.of(context);
    final String label = _directionLabel(l10n, field, descending);
    return Tooltip(
      message: descending
          ? l10n.librarySortDescending
          : l10n.librarySortAscending,
      child: FilledButton.tonalIcon(
        onPressed: () =>
            onSortChanged(librarySortForField(field, descending: !descending)),
        style: FilledButton.styleFrom(
          minimumSize: const Size(0, 40),
          padding: const EdgeInsets.symmetric(horizontal: 12),
        ),
        icon: AnimatedRotation(
          // `arrowBack` points left (←); -90° CCW points down (↓), +90° CW up (↑).
          turns: descending ? -0.25 : 0.25,
          duration: motion.resolveDuration(context, motion.standardDuration),
          curve: motion.emphasizedDecelerate,
          child: const Icon(AzuroseIcons.arrowBack, size: 16),
        ),
        label: Text(label, maxLines: 1, softWrap: false),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 10),
      child: LayoutBuilder(
        builder: (BuildContext context, BoxConstraints constraints) {
          final bool compactHeader = constraints.maxWidth < 720;
          return ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 40),
            child: Row(
              children: <Widget>[
                if (showPlayButtons &&
                    (showPlayButton || showShuffleButton)) ...<Widget>[
                  if (compactHeader) ...<Widget>[
                    if (showPlayButton) ...<Widget>[
                      IconButton.filled(
                        tooltip: playTooltip,
                        onPressed: playEnabled ? onPlay : null,
                        icon: const Icon(AzuroseIcons.playArrow),
                      ),
                      if (showShuffleButton) const SizedBox(width: 4),
                    ],
                    if (showShuffleButton)
                      IconButton.filledTonal(
                        tooltip: shuffleTooltip,
                        onPressed: playEnabled ? onShuffle : null,
                        icon: const Icon(AzuroseIcons.shuffle),
                      ),
                  ] else ...<Widget>[
                    if (showPlayButton) ...<Widget>[
                      Tooltip(
                        message: playTooltip,
                        child: FilledButton.icon(
                          onPressed: playEnabled ? onPlay : null,
                          icon: const Icon(AzuroseIcons.playArrow),
                          label: Text(l10n.playerPlay),
                        ),
                      ),
                      if (showShuffleButton) const SizedBox(width: 10),
                    ],
                    if (showShuffleButton)
                      Tooltip(
                        message: shuffleTooltip,
                        child: showPlayButton
                            ? FilledButton.tonalIcon(
                                onPressed: playEnabled ? onShuffle : null,
                                icon: const Icon(AzuroseIcons.shuffle),
                                label: Text(l10n.playerShuffle),
                              )
                            : FilledButton.icon(
                                onPressed: playEnabled ? onShuffle : null,
                                icon: const Icon(AzuroseIcons.shuffle),
                                label: Text(l10n.playerShuffle),
                              ),
                      ),
                  ],
                  const SizedBox(width: 10),
                ],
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
          );
        },
      ),
    );
  }
}
