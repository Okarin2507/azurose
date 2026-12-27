/// The non-blocking scan banner (UX_SPEC §8.4): while `ScanProgress` arrives
/// it shows the phase and counts with a Cancel action; when the scan finishes
/// it turns into the up-to-date (or cancelled) line for five seconds.
///
/// A global state (§8.4), so it lives in the shell rather than in Library:
/// it shows above every destination's content (never in the player bar),
/// and rows keep loading behind it as the library generation changes. The
/// five-second expiry lives in the projection store (which outlives this
/// widget), so navigating away and back never resurrects an expired banner.
/// Progress arrives through the projection store, which folds scan events
/// without rebuilding the lists behind the banner.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:azurose_ui/widgets/status_banner.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The scan banner above the shell's content area.
class ScanBanner extends ConsumerWidget {
  const ScanBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final (ScanProgress?, bool?) scan = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => (s.scanProgress, s.scanFinishedCancelled),
      ),
    );
    final ScanProgress? progress = scan.$1;
    final bool? finishedCancelled = scan.$2;
    final int trackCount = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.libraryMeta.trackCount ?? 0,
      ),
    );
    if (progress == null && finishedCancelled == null) {
      return const SizedBox.shrink();
    }
    final TextTheme text = Theme.of(context).textTheme;
    return StatusBannerCard(
      padding: const EdgeInsets.fromLTRB(14, 10, 12, 10),
      child: progress != null
          ? Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    ExcludeSemantics(
                      child: SizedBox.square(
                        dimension: 16,
                        child: AzuroseCircularProgress(
                          strokeWidth: 2,
                          value: progress.total > 0
                              ? progress.scanned / progress.total
                              : null,
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Text(
                        l10n.scanScanning(
                          progress.phase,
                          progress.scanned,
                          progress.total,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: text.labelLarge?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                    TextButton(
                      onPressed: () => ref
                          .read(libraryPlaybackProvider)
                          .cancelScan()
                          .ignore(),
                      style: TextButton.styleFrom(
                        visualDensity: VisualDensity.compact,
                        padding: const EdgeInsets.symmetric(horizontal: 8),
                      ),
                      child: Text(l10n.libraryCancelScan),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                ClipRRect(
                  borderRadius: BorderRadius.circular(4),
                  child: AzuroseLinearProgress(
                    value: progress.total > 0
                        ? progress.scanned / progress.total
                        : null,
                  ),
                ),
              ],
            )
          : Text(
              finishedCancelled!
                  ? l10n.scanCancelled
                  : l10n.scanUpToDate(trackCount),
              style: text.bodyMedium,
            ),
    );
  }
}
