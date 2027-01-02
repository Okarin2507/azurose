/// Settings → Backup and restore (UX_SPEC §6.2 group 9, actions only): one export entry
/// and one import entry; the file decides the import (ZIP backup merges — Replace stays
/// hidden until GAP-B5 — M3U8 adds a playlist, UX-D14).
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/background_jobs_controller.dart';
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

  /// The typed-path fallback when the platform has no picker (WP5.8).
  Future<String?> _typedPath(
    BuildContext context, {
    required String title,
    String? initialValue,
  }) => SettingsTextEntryDialog.show(
    context,
    title: title,
    label: AppLocalizations.of(context).settingsFilePath,
    confirmLabel: title,
    initialValue: initialValue ?? '',
  );

  Future<void> _exportBackup(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final String? path;
    try {
      path = await actions.pickBackupExportFile();
    } on PickerUnavailable {
      if (!context.mounted) {
        return;
      }
      final String? typed = await _typedPath(
        context,
        title: l10n.settingsExportBackup,
        initialValue: 'azurose-backup.zip',
      );
      if (typed == null || !context.mounted) {
        return;
      }
      final String chosen = typed;
      await _runBackupExport(context, ref, actions, chosen);
      return;
    } on Object catch (error) {
      debugPrint('BackupSection export picker failed: $error');
      if (context.mounted) {
        showSettingsPickerFailure(context, () => _exportBackup(context, ref));
      }
      return;
    }
    if (path == null || !context.mounted) {
      return;
    }
    final String chosen = path;
    await _runBackupExport(context, ref, actions, chosen);
  }

  Future<void> _runBackupExport(
    BuildContext context,
    WidgetRef ref,
    SettingsController actions,
    String chosen,
  ) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final BackgroundJobsController jobs = ref.read(
      backgroundJobsProvider.notifier,
    );
    jobs.start(
      id: BackgroundJobIds.backupExport,
      title: l10n.settingsExportBackup,
    );
    await runSettingsSave(context, () async {
      final bool ok = await actions.exportBackup(chosen);
      if (!ok) {
        jobs.finish(BackgroundJobIds.backupExport);
      }
      return ok;
    });
  }

  Future<void> _importBackup(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final String? picked;
    try {
      picked = await actions.pickPlaylistImportFile();
    } on PickerUnavailable {
      if (!context.mounted) {
        return;
      }
      final String? typed = await _typedPath(
        context,
        title: l10n.settingsImportBackup,
      );
      if (typed == null || !context.mounted) {
        return;
      }
      await _dispatchImport(context, ref, actions, typed);
      return;
    } on Object catch (error) {
      debugPrint('BackupSection import picker failed: $error');
      if (context.mounted) {
        showSettingsPickerFailure(context, () => _importBackup(context, ref));
      }
      return;
    }
    if (picked == null || !context.mounted) {
      return;
    }
    await _dispatchImport(context, ref, actions, picked);
  }

  Future<void> _dispatchImport(
    BuildContext context,
    WidgetRef ref,
    SettingsController actions,
    String path,
  ) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String lower = path.toLowerCase();
    final BackgroundJobsController jobs = ref.read(
      backgroundJobsProvider.notifier,
    );
    if (lower.endsWith('.zip')) {
      jobs.start(
        id: BackgroundJobIds.backupImport,
        title: l10n.settingsImportBackup,
      );
      await runSettingsSave(context, () async {
        final bool ok = await actions.importBackup(path);
        if (!ok) {
          jobs.finish(BackgroundJobIds.backupImport);
        }
        return ok;
      });
    } else if (lower.endsWith('.m3u') || lower.endsWith('.m3u8')) {
      jobs.start(
        id: BackgroundJobIds.backupImport,
        title: l10n.playlistImportStarted,
      );
      await runSettingsSave(context, () async {
        final bool ok = await actions.importPlaylist(path);
        if (!ok) {
          jobs.finish(BackgroundJobIds.backupImport);
        }
        return ok;
      });
    } else {
      ref
          .read(actionSnackBarProvider)
          .show(
            SnackMessage(
              text: l10n.settingsImportUnsupportedFile,
              isError: true,
            ),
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
