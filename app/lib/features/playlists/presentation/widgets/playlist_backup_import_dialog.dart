/// The backup ZIP import dialog (GAP-B5, UX_SPEC §4.4 header menu, §6.2 group 9).
///
/// A full backup offers Merge and Replace; Replace asks the §8.3 confirmation first, because
/// `replace: true` swaps every collection. A single-playlist export never opens this dialog.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Asks how to import [summary]; true = replace, false = merge, null = cancelled.
Future<bool?> showBackupImportDialog(
  BuildContext context,
  ZipArchiveSummary summary,
) => showDialog<bool>(
  context: context,
  builder: (BuildContext dialogContext) => AlertDialog(
    icon: const Icon(AzuroseIcons.folderOpen),
    title: Text(AppLocalizations.of(dialogContext).playlistBackupImportTitle),
    content: Text(
      AppLocalizations.of(dialogContext)
          .playlistBackupImportBody(summary.playlists, summary.liked),
    ),
    actions: <Widget>[
      TextButton(
        onPressed: () => Navigator.of(dialogContext).pop(),
        child: Text(AppLocalizations.of(dialogContext).commonCancel),
      ),
      TextButton(
        onPressed: () => Navigator.of(dialogContext).pop(false),
        child: Text(AppLocalizations.of(dialogContext).playlistBackupMerge),
      ),
      FilledButton(
        onPressed: () async {
          final bool? replace = await _confirmReplace(dialogContext);
          if (replace == null || !dialogContext.mounted) {
            return;
          }
          Navigator.of(dialogContext).pop(true);
        },
        child: Text(AppLocalizations.of(dialogContext).playlistBackupReplace),
      ),
    ],
  ),
);

Future<bool?> _confirmReplace(BuildContext context) => showDialog<bool>(
  context: context,
  builder: (BuildContext dialogContext) => AlertDialog(
    title: Text(AppLocalizations.of(dialogContext).playlistBackupReplaceTitle),
    content: Text(AppLocalizations.of(dialogContext).playlistBackupReplaceBody),
    actions: <Widget>[
      TextButton(
        onPressed: () => Navigator.of(dialogContext).pop(),
        child: Text(AppLocalizations.of(dialogContext).commonCancel),
      ),
      FilledButton(
        style: FilledButton.styleFrom(
          backgroundColor: Theme.of(dialogContext).colorScheme.error,
          foregroundColor: Theme.of(dialogContext).colorScheme.onError,
        ),
        onPressed: () => Navigator.of(dialogContext).pop(true),
        child: Text(AppLocalizations.of(dialogContext).playlistBackupReplace),
      ),
    ],
  ),
);
