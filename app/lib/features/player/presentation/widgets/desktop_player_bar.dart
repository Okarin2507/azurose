/// The desktop player bar (UX_SPEC §2.4 rule 1, §4.1 collapse rules, WP5.1).
///
/// Feature-private: the player bar imports it directly; it is not part of the
/// player barrel. Split out of `player_bar.dart` (review WP5.1 Nit 2).
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/player_overflow_menu.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The desktop player bar (UX_SPEC §2.4 rule 1, §4.1 collapse rules).
class DesktopPlayerBar extends ConsumerWidget {
  const DesktopPlayerBar({
    required this.playback,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.onCoverTap,
    required this.onQueuePressed,
    required this.onLyricsPressed,
    required this.queueActive,
    required this.lyricsActive,
    super.key,
  });

  final PlaybackState playback;
  final AudioState? audio;
  final PlatformState platform;
  final String? coverPath;
  final VoidCallback? onCoverTap;
  final VoidCallback? onQueuePressed;
  final VoidCallback? onLyricsPressed;
  final bool queueActive;
  final bool lyricsActive;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final bool playing = playback.playing;
    final Track? track = playback.current;
    // §2.4: the like button reflects the track's Favorites membership, the same
    // read the full player's heart uses (WP5.15b).
    final bool liked = track == null
        ? false
        : ref.watch(likedTrackProvider(track.key)).value ?? false;
    final AudioState audioState =
        audio ??
        const AudioState(
          volume: 1,
          muted: false,
          isDirect: false,
          bitPerfectKind: BitPerfect.unknown,
        );
    final QueueState queue =
        ref.watch(
          projectionProvider.select((ProjectionState s) => s.snapshot?.queue),
        ) ??
        const QueueState(
          revision: 0,
          playNextLen: 0,
          sourceLen: 0,
          playNextPos: 0,
          shuffle: false,
          repeat: RepeatMode.off,
          canNext: false,
          canPrevious: false,
        );

    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double width = constraints.maxWidth;
        // §4.1 collapse rules, in priority order: condensed puts shuffle /
        // repeat / lyrics / volume into the overflow menu; below 1200 dp the
        // volume slider drops (mute stays). The spec's medium class starts
        // condensation at 840 dp, but the full row measurably overflows
        // (RenderFlex) between 840 and ~1000 dp (review WP5.1 I6 test at
        // 880 dp), so condensation starts at 1000 dp where the row fits.
        // WP5.15b adds the like and (+pl) buttons; the bar tightens its
        // spacing below 1200 dp so 840 dp keeps zero overflow (§2.4 item 1).
        final bool medium = width < 1000;
        final bool showVolumeSlider = width >= 1200;
        final double gap = width < 1200 ? 12 : 16;

        final Widget transport = Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            if (!medium)
              IconButton(
                icon: const Icon(AzuroseIcons.shuffle),
                tooltip: l10n.playerShuffle,
                isSelected: queue.shuffle,
                onPressed: () => controller.toggleShuffle().ignore(),
              ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipPrevious),
              tooltip: l10n.playerPreviousTooltip,
              onPressed: queue.canPrevious
                  ? () => controller.previous().ignore()
                  : null,
            ),
            IconButton.filled(
              icon: Icon(playing ? AzuroseIcons.pause : AzuroseIcons.playArrow),
              tooltip: playing
                  ? l10n.playerPauseTooltip
                  : l10n.playerPlayTooltip,
              onPressed: () => controller.togglePlayPause().ignore(),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipNext),
              tooltip: l10n.playerNextTooltip,
              onPressed: queue.canNext
                  ? () => controller.next().ignore()
                  : null,
            ),
            if (!medium)
              IconButton(
                icon: Icon(
                  queue.repeat == RepeatMode.one
                      ? AzuroseIcons.repeatOne
                      : AzuroseIcons.repeat,
                ),
                tooltip: l10n.playerRepeat,
                isSelected: queue.repeat != RepeatMode.off,
                onPressed: () => controller.cycleRepeat().ignore(),
              ),
          ],
        );

        final Widget volumeControls = Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            IconButton(
              icon: Icon(
                audioState.muted || audioState.volume == 0
                    ? AzuroseIcons.volumeOff
                    : AzuroseIcons.volumeUp,
              ),
              tooltip: audioState.muted ? l10n.playerUnmute : l10n.playerMute,
              onPressed: () => controller.toggleMute().ignore(),
            ),
            if (showVolumeSlider)
              SizedBox(
                width: 120,
                child: Slider(
                  value: audioState.volume.clamp(0, 1).toDouble(),
                  semanticFormatterCallback: (double v) =>
                      '${l10n.playerVolume} ${(v * 100).round()}%',
                  onChanged: (double v) => controller.setVolume(v).ignore(),
                ),
              ),
          ],
        );

        return SizedBox(
          height: PlayerBar.barHeight,
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                maxWidth: PlayerBar.maxContentWidth,
              ),
              child: Padding(
                padding: EdgeInsets.symmetric(horizontal: gap),
                child: Row(
                  children: <Widget>[
                    Expanded(
                      // At medium width the two new bar actions squeeze the
                      // title block, so the cover/title and the seek split the
                      // row evenly instead of 3:5 (WP5.15b).
                      flex: medium ? 4 : 3,
                      child: NowPlayingSurface(
                        title: track?.title ?? l10n.playerNothingPlaying,
                        artist: track?.artist,
                        coverPath: coverPath,
                        coverLetter: track?.album,
                        onTap: onCoverTap,
                      ),
                    ),
                    // §2.4 item 1: like, then the transport.
                    IconButton(
                      icon: const Icon(AzuroseIcons.favorite),
                      isSelected: liked,
                      tooltip: liked
                          ? l10n.actionRemoveFromFavorites
                          : l10n.actionAddToFavorites,
                      onPressed: track == null
                          ? null
                          : () => commands.toggleLikeTracks(<String>[
                              track.key,
                            ]).ignore(),
                    ),
                    transport,
                    SizedBox(width: gap),
                    Expanded(
                      flex: medium ? 4 : 5,
                      child: SeekBar(
                        controller: controller,
                        trackKey: track?.key ?? '',
                        durationS: playback.durationS,
                        semanticLabel: l10n.playerSeek,
                      ),
                    ),
                    SizedBox(width: gap),
                    OutputChip(
                      status: platform.directStatus,
                      audioKind: audioState.bitPerfectKind,
                      streamInfo: platform.streamInfo,
                      // O4 (WP5.6): the audio panel, in place.
                      onPressed: () => showAudioPanel(context),
                    ),
                    if (!medium) volumeControls,
                    // §2.4 item 1: add to playlist after the volume control.
                    IconButton(
                      icon: const Icon(AzuroseIcons.playlistPlay),
                      tooltip: l10n.actionAddToPlaylist,
                      onPressed: track == null
                          ? null
                          : () => showAddToPlaylist(
                              context,
                              ref,
                              trackKeys: <String>[track.key],
                            ),
                    ),
                    if (!medium)
                      IconButton(
                        icon: const Icon(AzuroseIcons.lyrics),
                        tooltip: l10n.playerLyricsTooltip,
                        isSelected: lyricsActive,
                        onPressed: onLyricsPressed,
                      ),
                    IconButton(
                      icon: const Icon(AzuroseIcons.queueMusic),
                      tooltip: l10n.playerQueueTooltip,
                      isSelected: queueActive,
                      onPressed: onQueuePressed,
                    ),
                    PlayerOverflowMenu(
                      medium: medium,
                      queue: queue,
                      muted: audioState.muted,
                      onShuffle: () => controller.toggleShuffle().ignore(),
                      onRepeat: () => controller.cycleRepeat().ignore(),
                      onMute: () => controller.toggleMute().ignore(),
                      onLyrics: onLyricsPressed,
                      onFullPlayer: onCoverTap,
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}
