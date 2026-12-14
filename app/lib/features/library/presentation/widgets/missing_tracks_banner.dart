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
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The missing-files banner host.
class MissingTracksBanner extends ConsumerWidget {
  const MissingTracksBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final MissingTracks? missing = ref.watch(
      projectionProvider.select((ProjectionState s) => s.missingTracks),
    );
    if (missing == null || missing.count == 0) {
      return const SizedBox.shrink();
    }
    return MaterialBanner(
      leading: const Icon(AzuroseIcons.musicNote),
      content: Text(l10n.missingTracksBanner(missing.count)),
      actions: <Widget>[
        TextButton(
          onPressed: () => showMissingTracksDialog(context, ref, missing),
          child: Text(l10n.missingTracksReview),
        ),
        TextButton(
          onPressed: () =>
              ref.read(projectionProvider.notifier).dismissMissingTracks(),
          child: Text(l10n.commonDismiss),
        ),
      ],
    );
  }
}
