/// The Up next pane's footer (WP5.4, UX_SPEC §4.6): upcoming count (plus
/// total duration once every upcoming track is loaded) and Save.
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
    required this.canSave,
    required this.onSave,
    super.key,
  });

  final QueuePaneState pane;

  /// Whether there is anything to save (a playing or upcoming track).
  final bool canSave;
  final VoidCallback onSave;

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
    final Widget save = TextButton(
      onPressed: canSave ? onSave : null,
      child: Text(l10n.queueSaveAsPlaylist),
    );
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (MediaQuery.sizeOf(context).width < 600) {
          return Padding(
            padding: const EdgeInsets.fromLTRB(16, 4, 8, 4),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Text(summary),
                Align(alignment: Alignment.centerRight, child: save),
              ],
            ),
          );
        }
        return Row(
          children: <Widget>[
            const SizedBox(width: 16),
            Expanded(child: Text(summary)),
            save,
            const SizedBox(width: 8),
          ],
        );
      },
    );
  }
}
