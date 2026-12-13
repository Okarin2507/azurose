/// The one-time restored-from-backup dialog (UX_SPEC §8.4, WP5.13).
///
/// Shown by the shell when the projection first reports
/// `LibraryMeta.restoredFromBackup`: the library file was damaged and the
/// last good copy restored. Resolves true for "Rescan", false for "Dismiss"
/// (and null when dismissed by tapping outside, which counts as Dismiss).
///
/// "One-time" is owned by [restoredDialogShownProvider], a keep-alive
/// provider at the app root: the flag must survive the shell unmounting
/// (the full-player route lives outside the ShellRoute), or coming back
/// from the player would show the dialog — and rescan — again.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Whether the restored-from-backup dialog already showed this session.
final class RestoredDialogShownController extends Notifier<bool> {
  @override
  bool build() => false;

  /// Claims the one showing: true only for the first caller.
  bool claim() {
    if (state) {
      return false;
    }
    state = true;
    return true;
  }
}

/// The keep-alive one-time flag for the restored-from-backup dialog.
final NotifierProvider<RestoredDialogShownController, bool>
restoredDialogShownProvider =
    NotifierProvider<RestoredDialogShownController, bool>(
      RestoredDialogShownController.new,
      name: 'restoredDialogShown',
    );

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
