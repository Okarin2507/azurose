/// The floating bottom-right scan & ReplayGain progress card (UX_SPEC §8.4):
/// while `ScanProgress` arrives it shows the phase, counts, percentage, and a
/// Cancel action wired to the right engine command (library scan vs ReplayGain);
/// when a library scan finishes it shows the up-to-date (or cancelled) summary
/// for five seconds.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:azurose_ui/widgets/status_banner.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The floating scan / ReplayGain progress card at the bottom right.
class ScanBanner extends ConsumerWidget {
  const ScanBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ({ScanProgress? progress, bool? finishedCancelled, String? phase})
    scan = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => (
          progress: s.scanProgress,
          finishedCancelled: s.scanFinishedCancelled,
          phase: s.lastScanPhase,
        ),
      ),
    );
    final ScanProgress? progress = scan.progress;
    final bool? finishedCancelled = scan.finishedCancelled;
    final int trackCount = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.libraryMeta.trackCount ?? 0,
      ),
    );
    // ReplayGain emits its own completion notice with exact tagged/skipped counts,
    // so suppress the generic "Library up to date · N tracks" line after RG.
    if (progress == null &&
        (finishedCancelled == null || scan.phase == 'replaygain')) {
      return const SizedBox.shrink();
    }
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final double? fraction = progress != null && progress.total > 0
        ? (progress.scanned / progress.total).clamp(0.0, 1.0)
        : null;
    final bool isReplayGain = progress?.phase == 'replaygain';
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
                          value: fraction,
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
                    if (fraction != null) ...<Widget>[
                      const SizedBox(width: 6),
                      Text(
                        '${(fraction * 100).round()}%',
                        style: text.labelSmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                          fontFeatures: const <FontFeature>[
                            FontFeature.tabularFigures(),
                          ],
                        ),
                      ),
                    ],
                    TextButton(
                      onPressed: () {
                        final LibraryPlaybackController playback = ref.read(
                          libraryPlaybackProvider,
                        );
                        (isReplayGain
                                ? playback.cancelReplayGain()
                                : playback.cancelScan())
                            .ignore();
                      },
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
                  child: AzuroseLinearProgress(value: fraction),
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
