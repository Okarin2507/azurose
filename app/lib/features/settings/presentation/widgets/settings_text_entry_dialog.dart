/// A one-field text entry dialog (profile name, file path): file paths are typed here
/// only when the platform has no picker (WP5.8 fallback); the engine validates it.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:material_ui/material_ui.dart';

/// An [AlertDialog] with one text field; pops the trimmed text, or null on cancel.
class SettingsTextEntryDialog extends StatefulWidget {
  const SettingsTextEntryDialog({
    required this.title,
    required this.label,
    required this.confirmLabel,
    this.initialValue = '',
    super.key,
  });

  /// Shows the dialog and completes with the entered text (trimmed), or null when cancelled.
  static Future<String?> show(
    BuildContext context, {
    required String title,
    required String label,
    required String confirmLabel,
    String initialValue = '',
  }) => showDialog<String>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext context) => SettingsTextEntryDialog(
      title: title,
      label: label,
      confirmLabel: confirmLabel,
      initialValue: initialValue,
    ),
  );

  final String title;
  final String label;
  final String confirmLabel;
  final String initialValue;

  @override
  State<SettingsTextEntryDialog> createState() =>
      _SettingsTextEntryDialogState();
}

class _SettingsTextEntryDialogState extends State<SettingsTextEntryDialog> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.initialValue,
  );

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _submit() {
    final String text = _controller.text.trim();
    if (text.isNotEmpty) {
      Navigator.of(context).pop(text);
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(widget.title),
      content: TextField(
        controller: _controller,
        autofocus: true,
        decoration: InputDecoration(labelText: widget.label),
        textInputAction: TextInputAction.done,
        onSubmitted: (_) => _submit(),
        onChanged: (_) => setState(() {}),
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l10n.commonCancel),
        ),
        FilledButton(
          onPressed: _controller.text.trim().isEmpty ? null : _submit,
          child: Text(widget.confirmLabel),
        ),
      ],
    );
  }
}
