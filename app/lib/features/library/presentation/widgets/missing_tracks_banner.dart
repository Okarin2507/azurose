/// The O9 missing-files banner (GAP-E5, UX_SPEC §4.11): non-blocking, above every destination.
///
/// It shows only while the projection store holds the last `Library::MissingTracks` event; the
/// store clears it when a new scan starts, when the user dismisses it, or after a prune. "Review"
/// opens the confirmation dialog; "Dismiss" is a local dismissal until the next scan reports
/// missing files again.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/presentation/widgets/missing_tracks_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/status_banner.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The missing-files banner host.
class MissingTracksBanner extends ConsumerWidget {
  const MissingTracksBanner({this.navigatorKey, super.key});

  /// Navigator used to open the review dialog when this banner is mounted above
  /// the router's `Navigator` (inside `AppSnackBarHost`).
  final GlobalKey<NavigatorState>? navigatorKey;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final MissingTracks? missing = ref.watch(
      projectionProvider.select((ProjectionState s) => s.missingTracks),
    );
    if (missing == null || missing.count == 0) {
      return const SizedBox.shrink();
    }
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    return StatusBannerCard(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Row(
            children: <Widget>[
              Icon(AzuroseIcons.musicNote, size: 18, color: scheme.tertiary),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  l10n.missingTracksBanner(missing.count),
                  style: text.bodyMedium,
                ),
              ),
            ],
          ),
          const SizedBox(height: 6),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: <Widget>[
              TextButton(
                onPressed: () => ref
                    .read(projectionProvider.notifier)
                    .dismissMissingTracks(),
                style: TextButton.styleFrom(
                  visualDensity: VisualDensity.compact,
                ),
                child: Text(l10n.commonDismiss),
              ),
              const SizedBox(width: 4),
              TextButton(
                onPressed: () => showMissingTracksDialog(
                  navigatorKey?.currentContext ?? context,
                  ref,
                  missing,
                ),
                style: TextButton.styleFrom(
                  visualDensity: VisualDensity.compact,
                ),
                child: Text(l10n.missingTracksReview),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
