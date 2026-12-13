/// The persistent player bar and the compact mini player (UX_SPEC §2.4).
///
/// One widget for every width: the shell stacks it under the page content,
/// and the bar itself picks the compact mini layout (< 600 dp) or the desktop
/// bar with the §4.1 collapse rules (medium condenses into the overflow menu;
/// below 1100 dp the volume slider drops). It is dumb: it reads the
/// projection store and the cover lookup, calls [PlayerController], and never
/// touches the bridge (§3.8 Dart rule 2). The cover + title/artist block is
/// the shared [NowPlayingSurface]; position ticks rebuild only the seek bar
/// and the mini progress line (§7.3 rule 4).
///
/// WP5.1 adds the current track's cover (looked up in the bridge by
/// `currentCoverProvider`), the output / bit-perfect chip, shuffle / repeat /
/// volume transport and the queue / lyrics toggles. The shell owns what those
/// toggles do: open the supporting pane on wide windows, the full-player tabs
/// elsewhere (§2.2). Like and add-to-playlist wait for WP5.4's catalogue
/// wiring (the bridge has no favourites toggle yet).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/player_overflow_menu.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
// Hide material_ui's animation RepeatMode: the bridge model's enum of the
// same name is the one this file means.
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The player bar, or the compact mini player.
class PlayerBar extends ConsumerWidget {
  const PlayerBar({
    this.onCoverTap,
    this.onQueuePressed,
    this.onLyricsPressed,
    this.queueActive = false,
    this.lyricsActive = false,
    super.key,
  });

  /// UX_SPEC §2.4: 88 dp on desktop, 64 dp for the compact mini player.
  static const double barHeight = 88;
  static const double miniHeight = 64;

  /// D-25: the owner's 1920×1080 window is the primary layout, but the seek
  /// and transport row must not stretch across all of it (WP4.5 finding). The
  /// inner row caps at this width and centers; the bar surface still spans
  /// the window.
  static const double maxContentWidth = 1440;

  /// Opens the full player (shell supplies the navigation).
  final VoidCallback? onCoverTap;

  /// Queue toggle (`Q`): shell opens the pane or the full player.
  final VoidCallback? onQueuePressed;

  /// Lyrics toggle (`L`): shell opens the pane or the full player.
  final VoidCallback? onLyricsPressed;

  /// Whether the supporting pane shows "Up next" (toggle selected state).
  final bool queueActive;

  /// Whether the supporting pane shows "Lyrics" (toggle selected state).
  final bool lyricsActive;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final selected = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => (
          s.snapshot?.playback,
          s.snapshot?.audio,
          s.snapshot?.platform ?? const PlatformState.empty(),
        ),
      ),
    );
    final PlaybackState? playback = selected.$1;
    final AudioState? audio = selected.$2;
    final PlatformState platform = selected.$3;
    final Track? track = playback?.current;
    // UX_SPEC §4.1: the mini player hides when nothing is loaded; the desktop
    // bar has nothing to show either, and an empty 88 dp strip would only
    // push the page up.
    if (playback == null || track == null) {
      return const SizedBox.shrink();
    }
    final String? coverPath = ref.watch(currentCoverProvider);

    return Material(
      color: Theme.of(context).colorScheme.surfaceContainer,
      child: SafeArea(
        top: false,
        child: LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            if (constraints.maxWidth < 600) {
              return _MiniPlayer(
                playback: playback,
                audio: audio,
                platform: platform,
                coverPath: coverPath,
                onCoverTap: onCoverTap,
              );
            }
            return _DesktopPlayerBar(
              playback: playback,
              audio: audio,
              platform: platform,
              coverPath: coverPath,
              onCoverTap: onCoverTap,
              onQueuePressed: onQueuePressed,
              onLyricsPressed: onLyricsPressed,
              queueActive: queueActive,
              lyricsActive: lyricsActive,
            );
          },
        ),
      ),
    );
  }
}

/// The compact mini player (UX_SPEC §2.4 rule 5): cover, title and artist
/// (with the output state appended), play/pause and next over a thin
/// progress line; tap or swipe up expands, horizontal swipes skip.
class _MiniPlayer extends ConsumerWidget {
  const _MiniPlayer({
    required this.playback,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.onCoverTap,
  });

  final PlaybackState playback;
  final AudioState? audio;
  final PlatformState platform;
  final String? coverPath;
  final VoidCallback? onCoverTap;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool playing = playback.playing;
    final Track? track = playback.current;
    // §2.4 rule 5: the artist line carries the output state — and "Bit-perfect"
    // is only said for a Perfect verdict (a lossy direct stream reads Direct).
    final BitPerfect kind =
        platform.directStatus?.bitPerfectKind ??
        audio?.bitPerfectKind ??
        BitPerfect.unknown;
    final String? artist = track?.artist;
    final String? artistLine = artist == null
        ? null
        : switch (kind) {
            BitPerfect.perfect => l10n.playerArtistBitPerfect(artist),
            BitPerfect.direct => l10n.playerArtistDirect(artist),
            _ => artist,
          };
    return SizedBox(
      height: PlayerBar.miniHeight,
      child: GestureDetector(
        onHorizontalDragEnd: (DragEndDetails details) {
          final double velocity = details.primaryVelocity ?? 0;
          if (velocity > 300) {
            _run(controller.previous());
          } else if (velocity < -300) {
            _run(controller.next());
          }
        },
        onVerticalDragEnd: (DragEndDetails details) {
          if ((details.primaryVelocity ?? 0) < -300) {
            onCoverTap?.call();
          }
        },
        child: NowPlayingSurface(
          layout: NowPlayingLayout.mini,
          title: track?.title ?? l10n.playerNothingPlaying,
          artist: artistLine,
          coverPath: coverPath,
          coverLetter: track?.album,
          position: ref.watch(playbackPositionProvider),
          durationS: playback.durationS,
          onTap: onCoverTap,
          trailing: <Widget>[
            IconButton(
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
            const SizedBox(width: 4),
          ],
        ),
      ),
    );
  }
}

/// The desktop player bar (UX_SPEC §2.4 rule 1, §4.1 collapse rules).
class _DesktopPlayerBar extends ConsumerWidget {
  const _DesktopPlayerBar({
    required this.playback,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.onCoverTap,
    required this.onQueuePressed,
    required this.onLyricsPressed,
    required this.queueActive,
    required this.lyricsActive,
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
    final bool playing = playback.playing;
    final Track? track = playback.current;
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
        // §4.1 collapse rules, in priority order: medium condenses into the
        // overflow menu; below 1100 dp the volume slider drops (mute stays).
        final bool medium = width < 840;
        final bool showVolumeSlider = width >= 1100;

        final Widget transport = Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            if (!medium)
              IconButton(
                icon: const Icon(AzuroseIcons.shuffle),
                tooltip: l10n.playerShuffle,
                isSelected: queue.shuffle,
                onPressed: () => _run(controller.toggleShuffle()),
              ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipPrevious),
              tooltip: l10n.playerPreviousTooltip,
              onPressed: queue.canPrevious
                  ? () => _run(controller.previous())
                  : null,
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
              onPressed: queue.canNext ? () => _run(controller.next()) : null,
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
                onPressed: () => _run(controller.cycleRepeat()),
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
              onPressed: () => _run(controller.toggleMute()),
            ),
            if (showVolumeSlider)
              SizedBox(
                width: 120,
                child: Slider(
                  value: audioState.volume.clamp(0, 1).toDouble(),
                  semanticFormatterCallback: (double v) =>
                      '${l10n.playerVolume} ${(v * 100).round()}%',
                  onChanged: (double v) => _run(controller.setVolume(v)),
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
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: Row(
                  children: <Widget>[
                    Expanded(
                      flex: 3,
                      child: NowPlayingSurface(
                        title: track?.title ?? l10n.playerNothingPlaying,
                        artist: track?.artist,
                        coverPath: coverPath,
                        coverLetter: track?.album,
                        onTap: onCoverTap,
                      ),
                    ),
                    transport,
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
                    const SizedBox(width: 16),
                    OutputChip(
                      status: platform.directStatus,
                      audioKind: audioState.bitPerfectKind,
                      streamInfo: platform.streamInfo,
                      onPressed: () => context.go(SettingsRoutes.settings),
                    ),
                    if (!medium) volumeControls,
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
                      onShuffle: () => _run(controller.toggleShuffle()),
                      onRepeat: () => _run(controller.cycleRepeat()),
                      onMute: () => _run(controller.toggleMute()),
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

void _run(Future<void> action) {
  // The controller already catches and logs bridge failures.
  action.ignore();
}
