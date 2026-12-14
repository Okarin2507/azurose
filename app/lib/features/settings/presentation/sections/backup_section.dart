/// Settings → Backup and restore (UX_SPEC §6.2 group 9, actions only): one export entry
/// and one import entry; the file decides the import (ZIP backup merges — Replace stays
/// hidden until GAP-B5 — M3U8 adds a playlist, UX-D14).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_action_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_text_entry_dialog.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Backup and restore group section.
class BackupSection extends ConsumerWidget {
  const BackupSection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  Future<void> _exportBackup(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? path = await SettingsTextEntryDialog.show(
      context,
      title: l10n.settingsExportBackup,
      label: l10n.settingsFilePath,
      confirmLabel: l10n.settingsExportBackup,
      initialValue: 'azurose-backup.zip',
    );
    if (path == null || !context.mounted) {
      return;
    }
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    await runSettingsSave(context, () => actions.exportBackup(path));
  }

  Future<void> _importBackup(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? path = await SettingsTextEntryDialog.show(
      context,
      title: l10n.settingsImportBackup,
      label: l10n.settingsFilePath,
      confirmLabel: l10n.settingsImportBackup,
    );
    if (path == null || !context.mounted) {
      return;
    }
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final String lower = path.toLowerCase();
    if (lower.endsWith('.zip')) {
      await runSettingsSave(context, () => actions.importBackup(path));
    } else if (lower.endsWith('.m3u') || lower.endsWith('.m3u8')) {
      await runSettingsSave(context, () => actions.importPlaylist(path));
    } else {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(l10n.settingsImportUnsupportedFile)),
      );
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('exportBackup'))
          SettingsActionRow(
            title: l10n.settingsExportBackup,
            description: l10n.settingsExportBackupDescription,
            actionLabel: l10n.settingsExportBackup,
            onPressed: () => _exportBackup(context, ref),
          ),
        if (_show('importBackup'))
          SettingsActionRow(
            title: l10n.settingsImportBackup,
            description: l10n.settingsImportBackupDescription,
            actionLabel: l10n.settingsImportBackup,
            onPressed: () => _importBackup(context, ref),
          ),
      ],
    );
  }
}
