/// The settings save-failure surface (UX_SPEC §8.1 S13: "Couldn't save settings" +
/// "Retry"): runs a settings operation and, when it reports failure, shows the snackbar
/// whose action retries the same operation.
library;

import 'dart:async';

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

/// Shows the picker-failure snackbar (WP5.8 review r1): the native picker threw for a
/// reason other than being unavailable, so instead of silently doing nothing the
/// surface says so and offers to run the picker flow again.
void showSettingsPickerFailure(
  BuildContext context,
  Future<void> Function() retry, {
  String? detail,
}) {
  final AppLocalizations l10n = AppLocalizations.of(context);
  final String text = detail == null || detail.isEmpty
      ? l10n.settingsPickerFailed
      : '${l10n.settingsPickerFailed} ($detail)';
  ScaffoldMessenger.of(context).showSnackBar(
    SnackBar(
      content: Text(text),
      action: SnackBarAction(
        label: l10n.libraryRetry,
        onPressed: () => unawaited(retry()),
      ),
    ),
  );
}

/// Runs [save]; on a false result, shows the failure snackbar with a Retry action that
/// runs [save] again (every settings operation here is idempotent).
Future<void> runSettingsSave(
  BuildContext context,
  Future<bool> Function() save,
) async {
  final bool ok = await save();
  if (ok || !context.mounted) {
    return;
  }
  final AppLocalizations l10n = AppLocalizations.of(context);
  ScaffoldMessenger.of(context).showSnackBar(
    SnackBar(
      content: Text(l10n.settingsSaveFailed),
      action: SnackBarAction(
        label: l10n.libraryRetry,
        onPressed: () => unawaited(runSettingsSave(context, save)),
      ),
    ),
  );
}
