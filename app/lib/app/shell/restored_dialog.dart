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

import 'dart:async';

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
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

/// The shell-side flow that shows the dialog once per session (extracted
/// from `app_shell.dart`, WP5.3 review round 1): claim in
/// [restoredDialogShownProvider], show post-frame, rescan on choice.
final class RestoredDialogFlow {
  RestoredDialogFlow(this._ref);

  final WidgetRef _ref;
  bool _showing = false;

  /// Shows the dialog when [restored] first reports true this session.
  /// [mounted] answers for the calling State; [onRescan] runs on Rescan.
  void maybeShow(
    BuildContext context,
    bool restored, {
    required bool Function() mounted,
    required VoidCallback onRescan,
  }) {
    if (!restored || _showing) {
      return;
    }
    if (_ref.read(restoredDialogShownProvider)) {
      return;
    }
    _showing = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted()) {
        return;
      }
      unawaited(_show(context, mounted: mounted, onRescan: onRescan));
    });
  }

  Future<void> _show(
    BuildContext context, {
    required bool Function() mounted,
    required VoidCallback onRescan,
  }) async {
    // Claim before showing: another mount must not claim it again.
    if (!_ref.read(restoredDialogShownProvider.notifier).claim()) {
      _showing = false;
      return;
    }
    final AppLocalizations l10n = AppLocalizations.of(context);
    bool? rescan;
    try {
      rescan = await showRestoredFromBackupDialog(context, l10n);
    } finally {
      _showing = false;
    }
    if (rescan == true && mounted()) {
      onRescan();
    }
  }
}

/// Shows the dialog and resolves the user's choice.
Future<bool?> showRestoredFromBackupDialog(
  BuildContext context,
  AppLocalizations l10n,
) => showDialog<bool>(
  context: context,
  animationStyle: azuroseDialogAnimationStyle(context),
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
