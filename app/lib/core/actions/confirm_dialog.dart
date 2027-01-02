/// The §8.3 confirmation dialogs (WP5.6): one official `AlertDialog` shell for every
/// irreversible action.
///
/// Principle 7 (UX_SPEC §3.7) is the rule behind this file: reversible edits act and offer
/// Undo; only irreversible ones ask here. The destructive button carries the scheme's error
/// role, and the cancel action is the dialog's default focus so Enter never destroys anything.
library;

import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:material_ui/material_ui.dart';

/// Shows a confirmation dialog and resolves true when the user chose [confirmLabel].
///
/// Returns false on Cancel, Esc or a barrier tap. [destructive] paints the confirm label in the
/// error role; the dialog itself stays the official `AlertDialog`.
Future<bool> showConfirmDialog(
  BuildContext context, {
  required String title,
  required String body,
  required String confirmLabel,
  required String cancelLabel,
  bool destructive = false,
}) async {
  final ColorScheme scheme = Theme.of(context).colorScheme;
  final bool? confirmed = await showDialog<bool>(
    context: context,
    animationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext dialogContext) => AlertDialog(
      title: Text(title),
      content: Text(body),
      actions: <Widget>[
        TextButton(
          autofocus: true,
          onPressed: () => Navigator.of(dialogContext).pop(false),
          child: Text(cancelLabel),
        ),
        TextButton(
          onPressed: () => Navigator.of(dialogContext).pop(true),
          style: destructive
              ? TextButton.styleFrom(foregroundColor: scheme.error)
              : null,
          child: Text(confirmLabel),
        ),
      ],
    ),
  );
  return confirmed ?? false;
}
