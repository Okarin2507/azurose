/// The one-time restored-from-backup dialog (UX_SPEC §8.4, WP5.13).
///
/// Shown by the shell when the projection first reports
/// `LibraryMeta.restoredFromBackup`: the library file was damaged and the
/// last good copy restored. Resolves true for "Rescan", false for "Dismiss"
/// (and null when dismissed by tapping outside, which counts as Dismiss).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

/// Shows the dialog and resolves the user's choice.
Future<bool?> showRestoredFromBackupDialog(
  BuildContext context,
  AppLocalizations l10n,
) => showDialog<bool>(
  context: context,
  builder: (BuildContext dialogContext) => AlertDialog(
    title: Text(l10n.restoredTitle),
    content: Text(l10n.restoredBody),
    actions: <Widget>[
      TextButton(
        onPressed: () => Navigator.of(dialogContext).pop(false),
        child: Text(l10n.commonDismiss),
      ),
      TextButton(
        onPressed: () => Navigator.of(dialogContext).pop(true),
        child: Text(l10n.restoredRescan),
      ),
    ],
  ),
);
