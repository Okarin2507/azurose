/// The non-blocking scan banner (UX_SPEC §8.4): while `ScanProgress` arrives
/// it shows the phase and counts with a Cancel action; when the scan finishes
/// it turns into the up-to-date (or cancelled) line for five seconds.
///
/// Progress arrives through the projection store, which folds scan events
/// without rebuilding the lists behind the banner. The banner never blocks:
/// rows keep loading as the library generation changes.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The scan banner at the top of the Library destination.
class ScanBanner extends ConsumerStatefulWidget {
  const ScanBanner({super.key});

  @override
  ConsumerState<ScanBanner> createState() => _ScanBannerState();
}

class _ScanBannerState extends ConsumerState<ScanBanner> {
  /// How long the finished line stays before the banner hides itself.
  static const Duration _finishedVisibleFor = Duration(seconds: 5);

  Timer? _hideTimer;
  bool _finishedDismissed = false;

  @override
  void dispose() {
    _hideTimer?.cancel();
    super.dispose();
  }

  void _onScanChanged(
    (ScanProgress?, bool?)? previous,
    (ScanProgress?, bool?) next,
  ) {
    if (next.$1 != null) {
      _hideTimer?.cancel();
      if (_finishedDismissed) {
        setState(() => _finishedDismissed = false);
      }
      return;
    }
    if (next.$2 != null && (previous == null || previous.$2 == null)) {
      _hideTimer?.cancel();
      _hideTimer = Timer(_finishedVisibleFor, () {
        if (mounted) {
          setState(() => _finishedDismissed = true);
        }
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    ref.listen<(ScanProgress?, bool?)>(
      projectionProvider.select(
        (ProjectionState s) => (s.scanProgress, s.scanFinishedCancelled),
      ),
      _onScanChanged,
    );
    final (ScanProgress?, bool?) scan = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => (s.scanProgress, s.scanFinishedCancelled),
      ),
    );
    final ScanProgress? progress = scan.$1;
    final bool? finishedCancelled = scan.$2;
    if (progress == null && (finishedCancelled == null || _finishedDismissed)) {
      return const SizedBox.shrink();
    }
    final int trackCount = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.libraryMeta.trackCount ?? 0,
      ),
    );
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainerHighest,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
        child: Row(
          children: <Widget>[
            if (progress != null) ...<Widget>[
              Expanded(
                child: LinearProgressIndicator(
                  value: progress.total > 0
                      ? progress.scanned / progress.total
                      : null,
                ),
              ),
              const SizedBox(width: 16),
              Text(
                l10n.scanScanning(
                  progress.phase,
                  progress.scanned,
                  progress.total,
                ),
              ),
              TextButton(
                onPressed: () =>
                    ref.read(libraryPlaybackProvider).cancelScan().ignore(),
                child: Text(l10n.libraryCancelScan),
              ),
            ] else
              Text(
                finishedCancelled!
                    ? l10n.scanCancelled
                    : l10n.scanUpToDate(trackCount),
              ),
          ],
        ),
      ),
    );
  }
}
