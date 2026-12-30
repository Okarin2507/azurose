/// The Up next pane's footer (WP5.4, UX_SPEC §4.6): upcoming count (plus
/// total duration once every upcoming track is loaded) and the queue menu.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:material_ui/material_ui.dart';

/// Footer row under the queue list.
class QueueFooterSection extends StatelessWidget {
  const QueueFooterSection({
    required this.pane,
    this.overflowMenu,
    super.key,
  });

  final QueuePaneState pane;

  /// Optional inline queue settings button placed beside the summary.
  final Widget? overflowMenu;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final int upcoming = pane.playNextTotal + pane.sourceTotal;
    final bool allLoaded =
        pane.playNextItems.length == pane.playNextTotal &&
        pane.sourceItems.length == pane.sourceTotal;
    final double seconds =
        pane.playNextItems.fold<double>(
          0,
          (double sum, QueueItem item) => sum + item.track.durationS,
        ) +
        pane.sourceItems.fold<double>(
          0,
          (double sum, QueueItem item) => sum + item.track.durationS,
        );
    final String summary = allLoaded && seconds > 0
        ? l10n.queueFooterSummary(upcoming, formatDuration(seconds))
        : l10n.queueFooterTracks(upcoming);
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 4, 4, 4),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Text(
              summary,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
          ?overflowMenu,
        ],
      ),
    );
  }
}
