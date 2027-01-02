/// Settings → History and recaps (UX_SPEC §6.2 group 8): listening history switches and
/// the import / export / clear tools (the same actions as the Stats menu; clear confirms
/// with the listen count, §8.3).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/background_jobs_controller.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_action_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_text_entry_dialog.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The History and recaps group section.
class HistorySection extends ConsumerWidget {
  const HistorySection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  String _basename(String path) {
    final int slash = path.lastIndexOf(RegExp(r'[/\\]'));
    return slash >= 0 && slash + 1 < path.length
        ? path.substring(slash + 1)
        : path;
  }

  Future<void> _startImport(
    BuildContext context,
    WidgetRef ref,
    List<String> paths,
  ) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final BackgroundJobsController jobs = ref.read(
      backgroundJobsProvider.notifier,
    );
    final bool alreadyRunning = jobs.isActive(BackgroundJobIds.listenImport);
    if (!alreadyRunning) {
      jobs.start(
        id: BackgroundJobIds.listenImport,
        title: l10n.statsImporting(_basename(paths.first)),
      );
    }
    await runSettingsSave(context, () async {
      final bool ok = await actions.importHistory(paths);
      if (!ok && !alreadyRunning) {
        jobs.finish(BackgroundJobIds.listenImport);
      }
      return ok;
    });
  }

  Future<void> _startExport(
    BuildContext context,
    WidgetRef ref,
    String chosen, {
    required bool csv,
  }) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final BackgroundJobsController jobs = ref.read(
      backgroundJobsProvider.notifier,
    );
    jobs.start(
      id: BackgroundJobIds.listenExport,
      title: l10n.settingsExportHistory,
      detail: _basename(chosen),
    );
    await runSettingsSave(context, () async {
      final bool ok = await actions.exportHistory(chosen, csv: csv);
      if (!ok) {
        jobs.finish(BackgroundJobIds.listenExport);
      }
      return ok;
    });
  }

  Future<void> _importHistory(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final List<String> paths;
    try {
      paths = await actions.pickListenHistoryFiles();
    } on PickerUnavailable {
      if (!context.mounted) {
        return;
      }
      final String? path = await SettingsTextEntryDialog.show(
        context,
        title: l10n.settingsImportHistory,
        label: l10n.settingsFilePath,
        confirmLabel: l10n.settingsImportHistory,
      );
      if (path == null || !context.mounted) {
        return;
      }
      await _startImport(context, ref, <String>[path]);
      return;
    } on Object catch (error) {
      debugPrint('HistorySection import picker failed: $error');
      if (context.mounted) {
        showSettingsPickerFailure(context, () => _importHistory(context, ref));
      }
      return;
    }
    if (paths.isEmpty || !context.mounted) {
      return;
    }
    await _startImport(context, ref, paths);
  }

  Future<void> _exportHistory(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool? csv = await showDialog<bool>(
      context: context,
      animationStyle: azuroseDialogAnimationStyle(context),
      builder: (BuildContext context) => const _ExportHistoryDialog(),
    );
    if (csv == null || !context.mounted) {
      return;
    }
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final String? path;
    try {
      path = await actions.pickListenExportFile(csv: csv);
    } on PickerUnavailable {
      if (!context.mounted) {
        return;
      }
      final String? typed = await SettingsTextEntryDialog.show(
        context,
        title: l10n.settingsExportHistory,
        label: l10n.settingsFilePath,
        confirmLabel: l10n.settingsExportHistory,
        initialValue: csv ? 'azurose-listens.csv' : 'azurose-listens.jsonl',
      );
      if (typed == null || !context.mounted) {
        return;
      }
      await _startExport(context, ref, typed, csv: csv);
      return;
    } on Object catch (error) {
      debugPrint('HistorySection export picker failed: $error');
      if (context.mounted) {
        showSettingsPickerFailure(context, () => _exportHistory(context, ref));
      }
      return;
    }
    if (path == null || !context.mounted) {
      return;
    }
    await _startExport(context, ref, path, csv: csv);
  }

  Future<void> _clearHistory(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final int count = await actions.listensTotal() ?? 0;
    if (!context.mounted) {
      return;
    }
    final bool confirmed =
        await showDialog<bool>(
          context: context,
          animationStyle: azuroseDialogAnimationStyle(context),
          builder: (BuildContext context) => AlertDialog(
            title: Text(l10n.settingsClearHistoryTitle),
            content: Text(l10n.settingsClearHistoryBody(count)),
            actions: <Widget>[
              TextButton(
                onPressed: () => Navigator.of(context).pop(false),
                child: Text(l10n.commonCancel),
              ),
              FilledButton(
                onPressed: () => Navigator.of(context).pop(true),
                child: Text(l10n.settingsDeleteHistory),
              ),
            ],
          ),
        ) ??
        false;
    if (!confirmed || !context.mounted) {
      return;
    }
    await runSettingsSave(context, actions.clearHistory);
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final bool statsOn = settings.listeningStats;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('listeningStats'))
          SettingsSwitchRow(
            title: l10n.settingsListeningStats,
            description: l10n.settingsListeningStatsDescription,
            value: statsOn,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(listeningStats: value),
              ),
            ),
          ),
        if (_show('recapPopups'))
          SettingsSwitchRow(
            title: l10n.settingsRecapPopups,
            description: statsOn
                ? l10n.settingsRecapPopupsDescription
                : l10n.settingsRecapPopupsDisabledHint,
            value: settings.recapPopups,
            onChanged: statsOn
                ? (bool value) => runSettingsSave(
                    context,
                    () => actions.apply(
                      (AppSettings s) => s.copyWith(recapPopups: value),
                    ),
                  )
                : null,
          ),
        if (_show('importHistory'))
          SettingsActionRow(
            title: l10n.settingsImportHistory,
            description: l10n.settingsImportHistoryDescription,
            actionLabel: l10n.settingsImportHistory,
            onPressed: () => _importHistory(context, ref),
          ),
        if (_show('exportHistory'))
          SettingsActionRow(
            title: l10n.settingsExportHistory,
            description: l10n.settingsExportHistoryDescription,
            actionLabel: l10n.settingsExportHistory,
            onPressed: () => _exportHistory(context, ref),
          ),
        if (_show('clearHistory'))
          SettingsActionRow(
            title: l10n.settingsClearHistory,
            description: l10n.settingsClearHistoryDescription,
            actionLabel: l10n.settingsClearHistory,
            onPressed: () => _clearHistory(context, ref),
          ),
      ],
    );
  }
}

/// Format picker for the history export; the destination comes from the portal save
/// dialog (WP5.8) or the typed-path fallback.
class _ExportHistoryDialog extends StatefulWidget {
  const _ExportHistoryDialog();

  @override
  State<_ExportHistoryDialog> createState() => _ExportHistoryDialogState();
}

class _ExportHistoryDialogState extends State<_ExportHistoryDialog> {
  bool _csv = false;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(l10n.settingsExportHistory),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              return DropdownMenu<bool>(
                key: ValueKey<bool>(_csv),
                width: constraints.maxWidth,
                initialSelection: _csv,
                requestFocusOnTap: false,
                enableSearch: false,
                label: Text(l10n.settingsHistoryFormat),
                dropdownMenuEntries: <DropdownMenuEntry<bool>>[
                  DropdownMenuEntry<bool>(
                    value: false,
                    label: l10n.settingsHistoryFormatJsonl,
                  ),
                  DropdownMenuEntry<bool>(
                    value: true,
                    label: l10n.settingsHistoryFormatCsv,
                  ),
                ],
                onSelected: (bool? value) {
                  if (value != null) {
                    setState(() => _csv = value);
                  }
                },
              );
            },
          ),
        ],
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l10n.commonCancel),
        ),
        FilledButton(
          onPressed: () => Navigator.of(context).pop(_csv),
          child: Text(l10n.settingsExportHistory),
        ),
      ],
    );
  }
}
