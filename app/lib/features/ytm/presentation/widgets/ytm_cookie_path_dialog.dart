/// The cookies.txt path prompt used by the YouTube Music sign-in dialog (WP10.2c).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

/// An [AlertDialog] with one path field; pops the trimmed path, or null on cancel.
class YtmCookiePathDialog extends StatefulWidget {
  const YtmCookiePathDialog({
    required this.title,
    required this.label,
    required this.hint,
    required this.confirmLabel,
    super.key,
  });

  final String title;
  final String label;
  final String hint;
  final String confirmLabel;

  @override
  State<YtmCookiePathDialog> createState() => _YtmCookiePathDialogState();
}

class _YtmCookiePathDialogState extends State<YtmCookiePathDialog> {
  final TextEditingController _controller = TextEditingController();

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
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(widget.hint),
          const SizedBox(height: 8),
          TextField(
            controller: _controller,
            autofocus: true,
            decoration: InputDecoration(labelText: widget.label),
            onChanged: (_) => setState(() {}),
          ),
        ],
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l10n.commonCancel),
        ),
        FilledButton(
          onPressed: _controller.text.trim().isEmpty
              ? null
              : () => Navigator.of(context).pop(_controller.text.trim()),
          child: Text(widget.confirmLabel),
        ),
      ],
    );
  }
}
