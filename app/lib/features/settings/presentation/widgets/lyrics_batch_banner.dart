/// The O6 lyrics batch banner (WP5.6): the progress surface that stays visible after the batch
/// dialog is closed, with the running counts and a Cancel action.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/lyrics_batch_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/lyrics_batch_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The lyrics batch progress banner.
class LyricsBatchBanner extends ConsumerWidget {
  const LyricsBatchBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final LyricsBatchProgress? progress = ref.watch(
      projectionProvider.select(
        (ProjectionState state) => state.lyricsBatchProgress,
      ),
    );
    if (progress == null) {
      return const SizedBox.shrink();
    }
    return Material(
      color: Theme.of(context).colorScheme.surfaceContainerHighest,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
        child: Row(
          children: <Widget>[
            const Icon(AzuroseIcons.lyrics),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                progress.discoveredTotal > 0
                    ? l10n.lyricsBatchRunning(
                        progress.processed,
                        progress.discoveredTotal,
                      )
                    : l10n.lyricsBatchDiscovering,
              ),
            ),
            TextButton(
              onPressed: () => showLyricsBatchDialog(context),
              child: Text(l10n.lyricsBatchTitle),
            ),
            TextButton(
              onPressed: () => ref.read(lyricsBatchActionsProvider).cancel(),
              child: Text(l10n.lyricsBatchCancel),
            ),
          ],
        ),
      ),
    );
  }
}
