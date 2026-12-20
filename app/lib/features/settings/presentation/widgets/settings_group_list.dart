/// The settings group list (UX_SPEC §4.8): on wide windows the left list-detail pane
/// (selected row highlighted), on compact the index page (a tile per group with its
/// one-line summary and a chevron pushing the group page).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/application/settings_row_text_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The visible groups as tappable tiles.
class SettingsGroupList extends StatelessWidget {
  const SettingsGroupList({
    required this.groups,
    required this.selected,
    required this.onSelect,
    this.showTrailing = false,
    super.key,
  });

  final List<SettingsGroupId> groups;
  final SettingsGroupId? selected;
  final ValueChanged<SettingsGroupId> onSelect;

  /// Compact index tiles carry a chevron; the wide list-detail pane does not.
  final bool showTrailing;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // A transparent Material gives the tiles their own ink ancestor: the shell's surface
    // ColoredBox would otherwise sit between tile and Material and hide the splash.
    return Material(
      type: MaterialType.transparency,
      child: ListView(
        padding: const EdgeInsets.symmetric(vertical: 8),
        scrollCacheExtent: const ScrollCacheExtent.pixels(640),
        children: <Widget>[
          for (final SettingsGroupId group in groups)
            showTrailing
                ? _compactTile(context, l10n, group)
                : _wideTile(context, l10n, group),
        ],
      ),
    );
  }

  Widget _compactTile(
    BuildContext context,
    AppLocalizations l10n,
    SettingsGroupId group,
  ) => ListTile(
    leading: Icon(_iconFor(group)),
    title: Text(settingsGroupTitle(l10n, group)),
    subtitle: Text(settingsGroupSummary(l10n, group)),
    trailing: const Icon(AzuroseIcons.chevronRight),
    selected: group == selected,
    onTap: () => onSelect(group),
  );

  Widget _wideTile(
    BuildContext context,
    AppLocalizations l10n,
    SettingsGroupId group,
  ) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool selectedGroup = group == selected;
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    final RoundedRectangleBorder shape = RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(12),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
      child: AnimatedContainer(
        duration: disabled ? Duration.zero : Durations.short4,
        curve: Easing.standard,
        decoration: ShapeDecoration(
          shape: shape,
          color: selectedGroup ? scheme.secondaryContainer : Colors.transparent,
        ),
        child: Material(
          type: MaterialType.transparency,
          shape: shape,
          clipBehavior: Clip.antiAlias,
          child: ListTile(
            shape: shape,
            selected: selectedGroup,
            selectedColor: scheme.onSecondaryContainer,
            selectedTileColor: Colors.transparent,
            leading: Icon(_iconFor(group)),
            title: Text(settingsGroupTitle(l10n, group)),
            subtitle: Text(settingsGroupSummary(l10n, group)),
            onTap: () => onSelect(group),
          ),
        ),
      ),
    );
  }

  IconData _iconFor(SettingsGroupId group) => switch (group) {
    SettingsGroupId.playback => AzuroseIcons.playArrow,
    SettingsGroupId.audioOutput => AzuroseIcons.speaker,
    SettingsGroupId.equalizer => AzuroseIcons.equalizer,
    SettingsGroupId.library => AzuroseIcons.libraryMusic,
    SettingsGroupId.appearance => AzuroseIcons.palette,
    SettingsGroupId.online => AzuroseIcons.tune,
    SettingsGroupId.integrations => AzuroseIcons.menu,
    SettingsGroupId.history => AzuroseIcons.history,
    SettingsGroupId.backup => AzuroseIcons.folderOpen,
    SettingsGroupId.advanced => AzuroseIcons.settings,
    SettingsGroupId.about => AzuroseIcons.person,
  };
}
