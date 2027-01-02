/// The O9 Review dialog (GAP-E5, UX_SPEC §4.11 and §8.3).
///
/// Lists what the engine reported as missing and the roots it searched, then offers Keep (the
/// safe default, autofocused) and Remove. Remove sends `Library::PruneMissing` with those roots
/// and clears the banner when the command is accepted. The event does not yet separate a
/// removed drive from deleted files (GAP-E5), so the body stays literal and lists the roots
/// instead of guessing.
library;

import 'package:azurose/core/actions/confirm_dialog.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the O9 Review dialog for [missing].
Future<void> showMissingTracksDialog(
  BuildContext context,
  WidgetRef ref,
  MissingTracks missing,
) async {
  final AppLocalizations l10n = AppLocalizations.of(context);
  final String roots = missing.roots.isEmpty
      ? ''
      : '\n\n${l10n.missingTracksRoots}\n${missing.roots.join('\n')}';
  final bool confirmed = await showConfirmDialog(
    context,
    title: l10n.missingTracksDialogTitle,
    body: '${l10n.missingTracksDialogBody}$roots',
    confirmLabel: l10n.commonRemove,
    cancelLabel: l10n.commonKeep,
    destructive: true,
  );
  if (!confirmed) {
    return;
  }
  try {
    await ref.read(bridgeProvider).pruneMissing(missing.roots);
    if (!context.mounted) {
      return;
    }
    ref.read(projectionProvider.notifier).dismissMissingTracks();
  } on Object {
    // Leave the banner up: retrying is the only useful next step.
  }
}
