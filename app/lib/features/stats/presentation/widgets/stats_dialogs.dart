/// The Stats history-tools dialogs (WP5.7, UX_SPEC §4.9 ⋮ menu, §8.3): import path,
/// export path+format, the clear-history confirmation and the month/year picker.
///
/// Each function shows one dialog and returns the user's answer; the layout passes it to
/// the controller. The shapes follow the Settings history dialogs (WP5.5), which WP5.6's
/// file pickers will replace for both surfaces.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:material_ui/material_ui.dart';

/// Asks for one history file to import; null when cancelled.
Future<String?> showStatsImportDialog(BuildContext context) {
  final AppLocalizations l10n = AppLocalizations.of(context);
  return _showPathDialog(
    context,
    title: l10n.settingsImportHistory,
    confirmLabel: l10n.settingsImportHistory,
  );
}

/// Asks where to write the history export for an already-chosen format.
Future<String?> showStatsExportPathDialog(
  BuildContext context, {
  required bool csv,
}) {
  final AppLocalizations l10n = AppLocalizations.of(context);
  return _showPathDialog(
    context,
    title: l10n.settingsExportHistory,
    confirmLabel: l10n.settingsExportHistory,
    initialValue: csv ? 'azurose-listens.csv' : 'azurose-listens.jsonl',
  );
}

/// Asks where to write the history export and in which format; null when cancelled.
Future<({String path, bool csv})?> showStatsExportDialog(BuildContext context) {
  return showDialog<({String path, bool csv})>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext context) => const _StatsExportDialog(),
  );
}

/// Asks which format to export history as before opening the native save picker; null
/// when cancelled.
Future<bool?> showStatsExportFormatDialog(BuildContext context) {
  return showDialog<bool>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext context) => const _StatsExportFormatDialog(),
  );
}

Future<String?> _showPathDialog(
  BuildContext context, {
  required String title,
  required String confirmLabel,
  String initialValue = '',
}) {
  return showDialog<String>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext context) => _StatsPathDialog(
      title: title,
      confirmLabel: confirmLabel,
      initialValue: initialValue,
    ),
  );
}

/// Confirms clearing the whole history, naming [count] listens (UX_SPEC §8.3).
Future<bool> showStatsClearDialog(
  BuildContext context, {
  required int count,
}) async {
  final AppLocalizations l10n = AppLocalizations.of(context);
  final bool? confirmed = await showDialog<bool>(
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
  );
  return confirmed ?? false;
}

/// Confirms removing one source's imported listens.
Future<bool> showStatsClearSourceDialog(
  BuildContext context, {
  required String sourceLabel,
  int? count,
}) async {
  final AppLocalizations l10n = AppLocalizations.of(context);
  final String body = count != null
      ? l10n.statsClearSourceBody(count, sourceLabel)
      : l10n.statsClearSourceBodyAll(sourceLabel);
  final bool? confirmed = await showDialog<bool>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext context) => AlertDialog(
      title: Text(l10n.statsClearSourceTitle),
      content: Text(body),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(false),
          child: Text(l10n.commonCancel),
        ),
        FilledButton(
          onPressed: () => Navigator.of(context).pop(true),
          child: Text(l10n.statsClearSourceAction),
        ),
      ],
    ),
  );
  return confirmed ?? false;
}

/// Picks a month or a whole year (UX_SPEC §4.9's one time control); null when cancelled.
Future<RecapPeriod?> showStatsPeriodPicker(
  BuildContext context, {
  required RecapPeriod initial,
}) {
  return showDialog<RecapPeriod>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext context) =>
        _StatsPeriodPickerDialog(initial: initial),
  );
}

class _StatsPathDialog extends StatefulWidget {
  const _StatsPathDialog({
    required this.title,
    required this.confirmLabel,
    this.initialValue = '',
  });

  final String title;
  final String confirmLabel;
  final String initialValue;

  @override
  State<_StatsPathDialog> createState() => _StatsPathDialogState();
}

class _StatsPathDialogState extends State<_StatsPathDialog> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.initialValue,
  );

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(widget.title),
      content: TextField(
        key: const ValueKey<String>('statsHistoryPath'),
        controller: _controller,
        autofocus: true,
        decoration: InputDecoration(labelText: l10n.settingsFilePath),
        textInputAction: TextInputAction.done,
        onSubmitted: (String value) {
          if (value.trim().isNotEmpty) {
            Navigator.of(context).pop(value.trim());
          }
        },
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l10n.commonCancel),
        ),
        FilledButton(
          onPressed: () => Navigator.of(context).pop(_controller.text.trim()),
          child: Text(widget.confirmLabel),
        ),
      ],
    );
  }
}

class _StatsExportDialog extends StatefulWidget {
  const _StatsExportDialog();

  @override
  State<_StatsExportDialog> createState() => _StatsExportDialogState();
}

class _StatsExportDialogState extends State<_StatsExportDialog> {
  final TextEditingController _path = TextEditingController();
  bool _csv = false;

  @override
  void dispose() {
    _path.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(l10n.settingsExportHistory),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          TextField(
            key: const ValueKey<String>('statsExportPath'),
            controller: _path,
            autofocus: true,
            decoration: InputDecoration(labelText: l10n.settingsFilePath),
            textInputAction: TextInputAction.done,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 12),
          DropdownMenu<bool>(
            key: ValueKey<bool>(_csv),
            width: double.infinity,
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
          ),
        ],
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l10n.commonCancel),
        ),
        FilledButton(
          onPressed: _path.text.trim().isEmpty
              ? null
              : () =>
                    Navigator.of(context)
                        .pop((path: _path.text.trim(), csv: _csv)),
          child: Text(l10n.settingsExportHistory),
        ),
      ],
    );
  }
}

class _StatsExportFormatDialog extends StatefulWidget {
  const _StatsExportFormatDialog();

  @override
  State<_StatsExportFormatDialog> createState() =>
      _StatsExportFormatDialogState();
}

class _StatsExportFormatDialogState extends State<_StatsExportFormatDialog> {
  bool _csv = false;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(l10n.settingsExportHistory),
      content: LayoutBuilder(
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

class _StatsPeriodPickerDialog extends StatefulWidget {
  const _StatsPeriodPickerDialog({required this.initial});

  final RecapPeriod initial;

  @override
  State<_StatsPeriodPickerDialog> createState() =>
      _StatsPeriodPickerDialogState();
}

class _StatsPeriodPickerDialogState extends State<_StatsPeriodPickerDialog> {
  bool _wholeYear = false;
  late int _month;
  late int _year;

  static const int firstYear = 2000;

  @override
  void initState() {
    super.initState();
    final DateTime now = DateTime.now();
    _wholeYear = widget.initial.kind == RecapPeriodKind.year;
    _month = widget.initial.kind == RecapPeriodKind.month
        ? widget.initial.month
        : now.month;
    _year = widget.initial.canRecap ? widget.initial.year : now.year;
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final DateTime now = DateTime.now();
    final List<String> monthNames = statsMonthNames(locale);
    return AlertDialog(
      title: Text(l10n.statsPickTitle),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          SegmentedButton<bool>(
            segments: <ButtonSegment<bool>>[
              ButtonSegment<bool>(
                value: false,
                label: Text(l10n.statsMonthLabel),
              ),
              ButtonSegment<bool>(
                value: true,
                label: Text(l10n.statsYearLabel),
              ),
            ],
            selected: <bool>{_wholeYear},
            onSelectionChanged: (Set<bool> selection) {
              setState(() => _wholeYear = selection.first);
            },
          ),
          const SizedBox(height: 16),
          if (!_wholeYear)
            DropdownMenu<int>(
              key: const ValueKey<String>('statsPickMonth'),
              width: double.infinity,
              initialSelection: _month,
              requestFocusOnTap: false,
              enableSearch: false,
              label: Text(l10n.statsMonthLabel),
              dropdownMenuEntries: <DropdownMenuEntry<int>>[
                for (int month = 1; month <= 12; month++)
                  DropdownMenuEntry<int>(
                    value: month,
                    label: monthNames[month - 1],
                    enabled: _year < now.year || month <= now.month,
                  ),
              ],
              onSelected: (int? value) {
                if (value != null) {
                  setState(() => _month = value);
                }
              },
            ),
          if (!_wholeYear) const SizedBox(height: 12),
          DropdownMenu<int>(
            key: const ValueKey<String>('statsPickYear'),
            width: double.infinity,
            initialSelection: _year,
            requestFocusOnTap: false,
            enableSearch: false,
            label: Text(l10n.statsYearLabel),
            dropdownMenuEntries: <DropdownMenuEntry<int>>[
              for (int year = now.year; year >= firstYear; year--)
                DropdownMenuEntry<int>(value: year, label: '$year'),
            ],
            onSelected: (int? value) {
              if (value != null) {
                setState(() {
                  _year = value;
                  if (_year == now.year && _month > now.month) {
                    _month = now.month;
                  }
                });
              }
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
          onPressed: () => Navigator.of(context).pop(
            _wholeYear
                ? RecapPeriod.year(_year)
                : RecapPeriod.month(_year, _month),
          ),
          child: Text(l10n.statsShow),
        ),
      ],
    );
  }
}
