/// The "Save queue as playlist" dialog (WP5.4, UX_SPEC §4.6 S9/UX-D20).
///
/// One official [AlertDialog] with a single name field, prefilled with
/// `Queue · {date}` like the spec's default. Returns the chosen name, or
/// null when cancelled. The widget only collects the name; the queue
/// controller performs the save.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

/// The dialog's default playlist name for [date]: `Queue · 2026-12-14`.
String defaultQueuePlaylistName(DateTime date) {
  final String month = date.month.toString().padLeft(2, '0');
  final String day = date.day.toString().padLeft(2, '0');
  return 'Queue · ${date.year}-$month-$day';
}

/// Asks for the new playlist's name; null means cancelled.
Future<String?> showSaveQueueDialog(
  BuildContext context, {
  required String initialName,
}) {
  return showDialog<String>(
    context: context,
    builder: (BuildContext context) =>
        SaveQueueDialog(initialName: initialName),
  );
}

/// The save-queue name dialog.
class SaveQueueDialog extends StatefulWidget {
  const SaveQueueDialog({required this.initialName, super.key});

  /// Prefilled playlist name (the spec default, `Queue · {date}`).
  final String initialName;

  @override
  State<SaveQueueDialog> createState() => _SaveQueueDialogState();
}

class _SaveQueueDialogState extends State<SaveQueueDialog> {
  late final TextEditingController _controller;

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: widget.initialName)
      ..selection = TextSelection(
        baseOffset: 0,
        extentOffset: widget.initialName.length,
      );
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _submit() {
    final String name = _controller.text.trim();
    if (name.isEmpty) {
      return;
    }
    Navigator.of(context).pop(name);
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(l10n.queueSaveDialogTitle),
      content: TextField(
        controller: _controller,
        autofocus: true,
        decoration: InputDecoration(labelText: l10n.queuePlaylistNameLabel),
        onSubmitted: (_) => _submit(),
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l10n.dialogCancel),
        ),
        FilledButton(onPressed: _submit, child: Text(l10n.queueSaveAction)),
      ],
    );
  }
}
