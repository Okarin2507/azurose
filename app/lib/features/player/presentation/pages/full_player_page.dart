/// The full player (S11, UX_SPEC §3.1, §4.7): the shared now-playing surface
/// and the transport. WP5.3 adds lyrics, the queue and the audio tab.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The full-screen player route.
class FullPlayerPage extends ConsumerWidget {
  const FullPlayerPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlaybackState? playback = ref.watch(
      projectionProvider.select((ProjectionState s) => s.snapshot?.playback),
    );
    final Track? track = playback?.current;
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool playing = playback?.playing ?? false;
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.close),
          tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/library'),
        ),
        title: Text(track?.title ?? l10n.playerNothingPlaying),
      ),
      body: playback == null
          ? const SizedBox.shrink()
          : Column(
              children: <Widget>[
                Expanded(
                  child: Center(
                    child: NowPlayingSurface(
                      layout: NowPlayingLayout.full,
                      title: track?.title ?? l10n.playerNothingPlaying,
                      artist: track?.artist,
                      position: ref.watch(playbackPositionProvider),
                      durationS: playback.durationS,
                    ),
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 24),
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: <Widget>[
                      IconButton(
                        icon: const Icon(AzuroseIcons.skipPrevious),
                        tooltip: l10n.playerPreviousTooltip,
                        onPressed: () => controller.previous().ignore(),
                      ),
                      IconButton.filled(
                        icon: Icon(
                          playing ? AzuroseIcons.pause : AzuroseIcons.playArrow,
                        ),
                        tooltip: playing
                            ? l10n.playerPauseTooltip
                            : l10n.playerPlayTooltip,
                        onPressed: () => controller.togglePlayPause().ignore(),
                      ),
                      IconButton(
                        icon: const Icon(AzuroseIcons.skipNext),
                        tooltip: l10n.playerNextTooltip,
                        onPressed: () => controller.next().ignore(),
                      ),
                    ],
                  ),
                ),
              ],
            ),
    );
  }
}
