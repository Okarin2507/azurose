/// The compact full player's now-playing strip (WP5.3, UX_SPEC §4.7).
///
/// Seek line plus previous/play/next, pinned under the Up next, Lyrics and
/// Audio tabs so transport stays one tap away (UX principle 1). It reuses
/// the shared `SeekBar` (ticks rebuild only the seek row, §7.3 rule 4) and
/// shows the buffering spinner on the play button like the transport
/// section (§8.1 S11).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Seek + previous/play/next pinned at the bottom of the non-Playing tabs.
class NowPlayingStrip extends ConsumerWidget {
  const NowPlayingStrip({
    required this.playback,
    required this.queue,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final Track? track = playback.current;
    final bool playing = playback.playing;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainer,
      child: SafeArea(
        top: false,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: Row(
            children: <Widget>[
              Expanded(
                child: SeekBar(
                  controller: controller,
                  trackKey: track?.key ?? '',
                  durationS: playback.durationS,
                  semanticLabel: l10n.playerSeek,
                ),
              ),
              IconButton(
                icon: const Icon(AzuroseIcons.skipPrevious),
                tooltip: l10n.playerPreviousTooltip,
                onPressed: track != null && queue.canPrevious
                    ? () => controller.previous().ignore()
                    : null,
              ),
              IconButton.filled(
                icon: playback.buffering
                    ? const SizedBox.square(
                        dimension: 24,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      )
                    : Icon(
                        playing ? AzuroseIcons.pause : AzuroseIcons.playArrow,
                      ),
                tooltip: playing
                    ? l10n.playerPauseTooltip
                    : l10n.playerPlayTooltip,
                onPressed: track == null
                    ? null
                    : () => controller.togglePlayPause().ignore(),
              ),
              IconButton(
                icon: const Icon(AzuroseIcons.skipNext),
                tooltip: l10n.playerNextTooltip,
                onPressed: track != null && queue.canNext
                    ? () => controller.next().ignore()
                    : null,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
