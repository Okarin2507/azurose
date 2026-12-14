/// Settings → About (UX_SPEC §6.2 group 11): version, license, the official licenses page,
/// the project path, and the keyboard shortcuts reference table (§9).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/settings/application/about_shortcuts_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/shortcuts_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The About group section.
class AboutSection extends StatelessWidget {
  const AboutSection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('aboutVersion')) ...<Widget>[
          ListTile(
            title: Text(l10n.appTitle),
            subtitle: Text(l10n.settingsAboutVersion(kAzuroseVersion)),
          ),
          ListTile(
            title: Text(l10n.settingsAboutLicense),
            subtitle: Text(l10n.settingsAboutLicenseValue),
          ),
        ],
        if (_show('openSourceLicenses'))
          ListTile(
            title: Text(l10n.settingsOpenSourceLicenses),
            subtitle: Text(l10n.settingsOpenSourceLicensesDescription),
            trailing: const Icon(AzuroseIcons.chevronRight),
            onTap: () => showLicensePage(
              context: context,
              applicationName: l10n.appTitle,
              applicationVersion: kAzuroseVersion,
            ),
          ),
        if (_show('projectLink'))
          ListTile(
            title: Text(l10n.settingsProject),
            subtitle: Text(l10n.settingsProjectUrl),
          ),
        if (_show('keyboardShortcuts'))
          ListTile(
            title: Text(l10n.settingsKeyboardShortcuts),
            subtitle: Text(l10n.shortcutsSheetDescription),
            trailing: const Icon(AzuroseIcons.chevronRight),
            onTap: () => showShortcutsDialog(context),
          ),
      ],
    );
  }
}
