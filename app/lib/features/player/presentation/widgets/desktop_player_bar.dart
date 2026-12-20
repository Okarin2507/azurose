/// The desktop player bar (WP5.19b, after the legacy iced bar).
///
/// A balanced three-column layout at 88 dp:
/// - left: cover (tap opens the full player), the two-line title/artist
///   block and the like button;
/// - centre, dead-center in a constrained column: the transport row over
///   the seek bar, so neither stretches across a wide window;
/// - right (`MainAxisAlignment.end`): mute and the compact volume slider,
///   a subtle divider, add-to-playlist, queue, audio (the O4 panel) and
///   the full-player button, always visible.
///
/// There is no output-status pill on the bar any more: the bit-perfect /
/// shared-output state lives in the audio panel (the `tune` button) and in
/// the full player, its two proper homes. Below 1000 dp the bar condenses
/// (UX_SPEC §4.1): shuffle, repeat, lyrics, add-to-playlist and audio move
/// into the overflow menu, and the volume slider drops below 1150 dp
/// first. At 840 dp and above every column fits without overflowing; the
/// `< 760 dp` tier additionally folds the queue button into the menu.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/player_overflow_menu.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The desktop player bar: left track block, centred transport column,
/// right actions (`MainAxisAlignment.end`).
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

  /// Kept for the bar's construction contract with `PlayerBar`; the bar
  /// itself no longer shows the output chip (WP5.19b), so the platform
  /// state is read by the audio panel and the full player instead.
  final PlatformState platform;

  final String? coverPath;
  final VoidCallback? onCoverTap;
  final VoidCallback? onQueuePressed;

  /// Lyrics toggle (`L`): carried by the medium overflow menu; on wide
  /// windows the pane's Lyrics tab (Q/L) is the home, as in the legacy bar.
  final VoidCallback? onLyricsPressed;

  final bool queueActive;
  final bool lyricsActive;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final PlayerController controller = ref.read(playerControllerProvider);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final bool playing = playback.playing;
    final Track? track = playback.current;
    // The like button reflects the track's Favorites membership, the same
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

    // The bar's own action (playlist picker for the current track), shared
    // by the wide right cluster and the medium overflow menu.
    void showPlaylistPicker() {
      final Track? current = track;
      if (current == null) {
        return;
      }
      unawaited(
        showAddToPlaylist(context, ref, trackKeys: <String>[current.key]),
      );
    }

    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double width = constraints.maxWidth;
        // Collapse tiers (priority order, last item drops first): below
        // 1000 dp the secondary actions condense into the overflow menu;
        // below 760 dp the queue button folds in too; the volume slider
        // shows from 1150 dp up. The full-player button and the queue
        // button (from 760 dp) never hide at wide widths.
        final bool medium = width < 1000;
        final bool narrow = width < 760;
        final bool wide = width >= 1280;
        final bool showVolumeSlider = width >= 1150;
        final double padH = medium ? 12 : 20;
        final double columnGap = medium ? 10 : 16;
        final double usable = width - padH * 2 - columnGap * 2;
        // Dead-center column, as in the legacy bar: about a third of the
        // usable width when condensed, up to 540 dp when wide, so the
        // sides split the rest equally and the centre stays centred.
        final double centerW = medium
            ? (usable * 0.34).clamp(200.0, 340.0)
            : (usable * 0.35).clamp(360.0, 540.0);
        final double rightGap = wide ? 2 : 4;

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
              icon: const Icon(AzuroseIcons.skipPrevious, fill: 1),
              tooltip: l10n.playerPreviousTooltip,
              onPressed: queue.canPrevious
                  ? () => controller.previous().ignore()
                  : null,
            ),
            IconButton.filled(
              icon: Icon(
                playing ? AzuroseIcons.pause : AzuroseIcons.playArrow,
                fill: 1,
              ),
              tooltip: playing
                  ? l10n.playerPauseTooltip
                  : l10n.playerPlayTooltip,
              onPressed: () => controller.togglePlayPause().ignore(),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipNext, fill: 1),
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

        final Widget center = SizedBox(
          width: centerW,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              transport,
              const SizedBox(height: 2),
              // The seek slider sizes itself to a bounded height, so the
              // centre column gets an explicit slim row (the legacy bar's
              // seek track is 20 dp); without it the slider would claim
              // the whole bar height and overflow the column.
              SizedBox(
                height: 32,
                child: SeekBar(
                  controller: controller,
                  trackKey: track?.key ?? '',
                  durationS: playback.durationS,
                  semanticLabel: l10n.playerSeek,
                ),
              ),
            ],
          ),
        );

        // The right cluster as one list, spaced uniformly: mute, the
        // compact slider (from 1150 dp), the divider, then playlist /
        // queue (from 760 dp) / audio / fullscreen. Below 1000 dp the
        // playlist and audio buttons fold into the trailing overflow.
        final List<Widget> rightItems = <Widget>[
          IconButton(
            icon: Icon(
              audioState.muted || audioState.volume == 0
                  ? AzuroseIcons.volumeOff
                  : AzuroseIcons.volumeUp,
              fill: 1,
            ),
            tooltip: audioState.muted ? l10n.playerUnmute : l10n.playerMute,
            onPressed: () => controller.toggleMute().ignore(),
          ),
          if (showVolumeSlider)
            SizedBox(
              width: 72,
              height: 36,
              child: Slider(
                value: audioState.volume.clamp(0, 1).toDouble(),
                semanticFormatterCallback: (double v) =>
                    '${l10n.playerVolume} ${(v * 100).round()}%',
                onChanged: (double v) => controller.setVolume(v).ignore(),
              ),
            ),
          if (!medium) ...<Widget>[
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 2),
              child: Container(
                width: 1,
                height: 22,
                color: scheme.outlineVariant,
              ),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.playlistAdd),
              tooltip: l10n.actionAddToPlaylist,
              onPressed: track == null ? null : showPlaylistPicker,
            ),
          ],
          if (!narrow)
            IconButton(
              icon: const Icon(AzuroseIcons.queueMusic),
              tooltip: l10n.playerQueueTooltip,
              isSelected: queueActive,
              onPressed: onQueuePressed,
            ),
          if (wide)
            IconButton(
              icon: const Icon(AzuroseIcons.lyrics),
              tooltip: l10n.playerLyricsTooltip,
              isSelected: lyricsActive,
              onPressed: onLyricsPressed,
            ),
          if (!medium)
            IconButton(
              icon: const Icon(AzuroseIcons.tune),
              tooltip: l10n.playerAudio,
              onPressed: () => showAudioPanel(context),
            ),
          IconButton(
            icon: const Icon(AzuroseIcons.openInFull),
            tooltip: l10n.playerFull,
            onPressed: onCoverTap,
          ),
          if (medium)
            PlayerOverflowMenu(
              queue: queue,
              muted: audioState.muted,
              narrow: narrow,
              onQueue: onQueuePressed,
              onShuffle: () => controller.toggleShuffle().ignore(),
              onRepeat: () => controller.cycleRepeat().ignore(),
              onMute: () => controller.toggleMute().ignore(),
              onLyrics: onLyricsPressed,
              onAddToPlaylist: track == null ? null : showPlaylistPicker,
              onAudio: () => showAudioPanel(context),
            ),
        ];
        final List<Widget> rightChildren = <Widget>[];
        for (final Widget item in rightItems) {
          if (rightChildren.isNotEmpty) {
            rightChildren.add(SizedBox(width: rightGap));
          }
          rightChildren.add(item);
        }
        final Widget right = Row(
          mainAxisAlignment: MainAxisAlignment.end,
          children: rightChildren,
        );

        return Material(
          color: scheme.surfaceContainer,
          child: DecoratedBox(
            decoration: BoxDecoration(
              border: Border(
                top: BorderSide(
                  color: scheme.outlineVariant.withValues(alpha: 0.45),
                ),
              ),
            ),
            child: SizedBox(
              height: PlayerBar.barHeight,
              child: Padding(
                padding: EdgeInsets.symmetric(horizontal: padH, vertical: 2),
                child: Row(
                  children: <Widget>[
                    Expanded(
                      child: Align(
                        alignment: Alignment.centerLeft,
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: <Widget>[
                            Flexible(
                              child: NowPlayingSurface(
                                title:
                                    track?.title ?? l10n.playerNothingPlaying,
                                artist: track?.artist,
                                coverPath: coverPath,
                                coverLetter: track?.album,
                                coverExtent: 52,
                                onTap: onCoverTap,
                              ),
                            ),
                            const SizedBox(width: 8),
                            IconButton(
                              icon: Icon(
                                AzuroseIcons.favorite,
                                fill: liked ? 1 : 0,
                                color: liked ? scheme.tertiary : null,
                              ),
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
                          ],
                        ),
                      ),
                    ),
                    SizedBox(width: columnGap),
                    center,
                    SizedBox(width: columnGap),
                    Expanded(child: right),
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
