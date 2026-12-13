/// The persistent player bar (UX_SPEC §2.4).
///
/// One widget for every width: the shell stacks it under the page content, and the bar itself
/// picks the compact mini layout (< 600 dp) or the desktop bar. It is dumb: it reads the
/// projection store, calls [PlayerController], and never touches the bridge (§3.8 Dart rule 2).
/// The cover + title/artist block is the shared [NowPlayingSurface], so the bar, the mini player
/// and the full player cannot drift apart.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The player bar, or the compact mini player.
class PlayerBar extends ConsumerWidget {
  const PlayerBar({super.key});

  /// UX_SPEC §2.4: 88 dp on desktop, 64 dp for the compact mini player.
  static const double barHeight = 88;
  static const double miniHeight = 64;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final PlaybackState? playback = ref.watch(
      projectionProvider.select((ProjectionState s) => s.snapshot?.playback),
    );
    final Track? track = playback?.current;
    // UX_SPEC §4.1: the mini player hides when nothing is loaded; the desktop bar has nothing to
    // show either, and an empty 88 dp strip would only push the page up.
    if (playback == null || track == null) {
      return const SizedBox.shrink();
    }

    return Material(
      color: Theme.of(context).colorScheme.surfaceContainer,
      child: SafeArea(
        top: false,
        child: LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            if (constraints.maxWidth < 600) {
              return _MiniPlayer(playback: playback);
            }
            return _DesktopPlayerBar(playback: playback);
          },
        ),
      ),
    );
  }
}

class _MiniPlayer extends ConsumerWidget {
  const _MiniPlayer({required this.playback});

  final PlaybackState playback;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool playing = playback.playing;
    final Track? track = playback.current;
    return SizedBox(
      height: PlayerBar.miniHeight,
      child: Row(
        children: <Widget>[
          Expanded(
            child: NowPlayingSurface(
              layout: NowPlayingLayout.mini,
              title: track?.title ?? l10n.playerNothingPlaying,
              artist: track?.artist,
              position: ref.watch(playbackPositionProvider),
              durationS: playback.durationS,
            ),
          ),
          IconButton(
            icon: Icon(playing ? AzuroseIcons.pause : AzuroseIcons.playArrow),
            tooltip: playing ? l10n.playerPauseTooltip : l10n.playerPlayTooltip,
            onPressed: () => _run(controller.togglePlayPause()),
          ),
          IconButton(
            icon: const Icon(AzuroseIcons.skipNext),
            tooltip: l10n.playerNextTooltip,
            onPressed: () => _run(controller.next()),
          ),
          const SizedBox(width: 4),
        ],
      ),
    );
  }
}

class _DesktopPlayerBar extends ConsumerWidget {
  const _DesktopPlayerBar({required this.playback});

  final PlaybackState playback;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool playing = playback.playing;
    final Track? track = playback.current;

    return SizedBox(
      height: PlayerBar.barHeight,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Row(
          children: <Widget>[
            Expanded(
              flex: 3,
              // TODO(P5.1): the playback Track carries no cover path yet; the
              // bridge snapshot gains one with the shell's cover work.
              child: NowPlayingSurface(
                title: track?.title ?? l10n.playerNothingPlaying,
                artist: track?.artist,
              ),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipPrevious),
              tooltip: l10n.playerPreviousTooltip,
              onPressed: () => _run(controller.previous()),
            ),
            IconButton.filled(
              icon: Icon(playing ? AzuroseIcons.pause : AzuroseIcons.playArrow),
              tooltip: playing
                  ? l10n.playerPauseTooltip
                  : l10n.playerPlayTooltip,
              onPressed: () => _run(controller.togglePlayPause()),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipNext),
              tooltip: l10n.playerNextTooltip,
              onPressed: () => _run(controller.next()),
            ),
            const SizedBox(width: 16),
            Expanded(
              flex: 5,
              child: SeekBar(
                controller: controller,
                trackKey: track?.key ?? '',
                durationS: playback.durationS,
                semanticLabel: l10n.playerSeek,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

void _run(Future<void> action) {
  // The controller already catches and logs bridge failures.
  action.ignore();
}
