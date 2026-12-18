/// The raw Cookie header paste prompt used by the YouTube Music sign-in dialog (WP10.2c).
///
/// The text is never logged or stored in provider state; it only leaves the field
/// when the dialog pops the submitted value.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

/// A multiline Cookie header prompt.
class YtmCookieHeaderDialog extends StatefulWidget {
  const YtmCookieHeaderDialog({
    required this.title,
    required this.body,
    required this.placeholder,
    required this.confirmLabel,
    super.key,
  });

  final String title;
  final String body;
  final String placeholder;
  final String confirmLabel;

  @override
  State<YtmCookieHeaderDialog> createState() => _YtmCookieHeaderDialogState();
}

class _YtmCookieHeaderDialogState extends State<YtmCookieHeaderDialog> {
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
          Text(widget.body),
          const SizedBox(height: 8),
          TextField(
            controller: _controller,
            autofocus: true,
            minLines: 3,
            maxLines: 6,
            decoration: InputDecoration(hintText: widget.placeholder),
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
              : () => Navigator.of(context).pop(_controller.text),
          child: Text(widget.confirmLabel),
        ),
      ],
    );
  }
}
