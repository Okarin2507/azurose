/// The O6 lyrics batch banner (WP5.6): the progress surface that stays visible after the batch
/// dialog is closed, with the running counts and a Cancel action.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/lyrics_batch_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/lyrics_batch_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:azurose_ui/widgets/status_banner.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The lyrics batch progress banner.
class LyricsBatchBanner extends ConsumerWidget {
  const LyricsBatchBanner({this.navigatorKey, super.key});

  /// Navigator used to open the batch dialog when this banner is mounted above
  /// the router's `Navigator` (inside `AppSnackBarHost`).
  final GlobalKey<NavigatorState>? navigatorKey;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool hasOverlay = Overlay.maybeOf(context) != null;
    final LyricsBatchProgress? progress = ref.watch(
      projectionProvider.select(
        (ProjectionState state) => state.lyricsBatchProgress,
      ),
    );
    if (progress == null) {
      return const SizedBox.shrink();
    }
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final double? fraction = progress.discoveredTotal > 0
        ? (progress.processed / progress.discoveredTotal).clamp(0.0, 1.0)
        : null;
    return StatusBannerCard(
      child: Column(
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
                  progress.discoveredTotal > 0
                      ? l10n.lyricsBatchRunning(
                          progress.processed,
                          progress.discoveredTotal,
                        )
                      : l10n.lyricsBatchDiscovering,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: text.labelLarge?.copyWith(fontWeight: FontWeight.w600),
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
              Semantics(
                label: hasOverlay ? null : l10n.lyricsBatchTitle,
                child: IconButton(
                  icon: const Icon(AzuroseIcons.openInFull, size: 16),
                  tooltip: hasOverlay ? l10n.lyricsBatchTitle : null,
                  onPressed: () => showLyricsBatchDialog(
                    navigatorKey?.currentContext ?? context,
                  ),
                  style: IconButton.styleFrom(
                    minimumSize: const Size(28, 28),
                    maximumSize: const Size(28, 28),
                    padding: EdgeInsets.zero,
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  ),
                ),
              ),
              Semantics(
                label: hasOverlay ? null : l10n.lyricsBatchCancel,
                child: IconButton(
                  icon: const Icon(AzuroseIcons.close, size: 16),
                  tooltip: hasOverlay ? l10n.lyricsBatchCancel : null,
                  onPressed: () =>
                      ref.read(lyricsBatchActionsProvider).cancel(),
                  style: IconButton.styleFrom(
                    minimumSize: const Size(28, 28),
                    maximumSize: const Size(28, 28),
                    padding: EdgeInsets.zero,
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          ClipRRect(
            borderRadius: BorderRadius.circular(4),
            child: AzuroseLinearProgress(value: fraction),
          ),
        ],
      ),
    );
  }
}
