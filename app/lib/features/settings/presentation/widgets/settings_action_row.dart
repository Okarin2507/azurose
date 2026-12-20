/// A settings action row: title, one-line description and a tonal filled button naming the
/// result (UX_SPEC §6.2 actions, §10.1: buttons are verbs).
library;

import 'package:material_ui/material_ui.dart';

/// One settings action (scan, import, export, …).
class SettingsActionRow extends StatelessWidget {
  const SettingsActionRow({
    required this.title,
    required this.description,
    required this.actionLabel,
    required this.onPressed,
    super.key,
  });

  /// What the action acts on (a noun phrase, UX_SPEC §10.5).
  final String title;

  /// One sentence saying what the action does.
  final String description;

  /// The button label: a verb naming the result.
  final String actionLabel;

  /// Null disables the action (the description then states why).
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        ListTile(title: Text(title), subtitle: Text(description)),
        Padding(
          padding: EdgeInsets.fromLTRB(
            16,
            compact ? 0 : 4,
            16,
            compact ? 12 : 16,
          ),
          child: FilledButton.tonal(
            onPressed: onPressed,
            child: Text(actionLabel),
          ),
        ),
      ],
    );
  }
}
