/// The playing row at the top of the Up next pane (WP5.4, UX_SPEC §4.6).
///
/// Cover (or the equalizer glyph while no cover path resolves), title in
/// the `primary` role, elapsed/total — the label listens to the position
/// notifier itself so ticks rebuild only it (§7.3 rule 4) — and the Track
/// catalogue menu for the current track.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The current track's row in the Up next pane.
class QueueNowPlayingRow extends ConsumerWidget {
  const QueueNowPlayingRow({
    required this.track,
    required this.currentRef,
    super.key,
  });

  final Track track;

  /// Where the track sits in the queue (for the catalogue target), if known.
  final QueueRef? currentRef;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? coverPath = ref.watch(currentCoverProvider);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final ValueNotifier<double> position = ref.watch(playbackPositionProvider);
    final Widget trailing;
    if (MediaQuery.sizeOf(context).width < 600) {
      trailing = ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 148),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            Flexible(
              child: ValueListenableBuilder<double>(
                valueListenable: position,
                builder:
                    (
                      BuildContext context,
                      double seconds,
                      Widget? child,
                    ) => Text(
                      '${formatDuration(seconds)} / ${formatDuration(track.durationS)}',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: text.labelMedium,
                    ),
              ),
            ),
            ActionMenuButton(
              tooltip: l10n.actionMoreOptions,
              sections: TrackActions.menu(
                ref.read(catalogueCommandsProvider),
                l10n,
                TrackTarget(
                  trackKey: track.key,
                  title: track.title,
                  queueSection: currentRef?.section,
                  queueIndex: currentRef?.index,
                ),
              ),
            ),
          ],
        ),
      );
    } else {
      trailing = Row(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          ValueListenableBuilder<double>(
            valueListenable: position,
            builder: (BuildContext context, double seconds, Widget? child) =>
                Text(
                  '${formatDuration(seconds)} / ${formatDuration(track.durationS)}',
                  style: text.labelMedium,
                ),
          ),
          ActionMenuButton(
            tooltip: l10n.actionMoreOptions,
            sections: TrackActions.menu(
              ref.read(catalogueCommandsProvider),
              l10n,
              TrackTarget(
                trackKey: track.key,
                title: track.title,
                queueSection: currentRef?.section,
                queueIndex: currentRef?.index,
              ),
            ),
          ),
        ],
      );
    }
    return ListTile(
      selected: true,
      leading: SizedBox(
        width: 40,
        height: 40,
        child: coverPath != null
            ? CoverImage(path: coverPath, letter: track.album)
            : Icon(
                AzuroseIcons.equalizer,
                fill: 1,
                color: scheme.primary,
                semanticLabel: l10n.trackPlaying,
              ),
      ),
      title: Text(
        track.title,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: text.bodyLarge?.copyWith(color: scheme.primary),
      ),
      subtitle: Text(
        track.artist,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
      ),
      trailing: trailing,
    );
  }
}
