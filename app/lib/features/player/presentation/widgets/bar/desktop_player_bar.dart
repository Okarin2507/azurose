/// The desktop player bar (WP5.19b/WP-DESK-1, after legacy iced
/// `player_bar.rs`): a balanced three-column 94 dp bar.
///
/// Left: a crisp 52 dp cover (tap opens the full player), the two-line
/// title/artist block and the like heart tucked beside it. Centre: the
/// transport row with a 48 dp filled play/pause button over the slim seek
/// bar. Right: mute + volume (wheel and tooltip), a hairline divider with
/// breathing room, then the 5 clean actions (playlist, queue, audio,
/// mini-player, full-player — matching legacy iced; Lyrics stays in the
/// full player, supporting pane (`L`) and condensed overflow menu). Below
/// 1000 dp secondary actions condense into the overflow menu; the volume
/// slider shows from 1140 dp (80 dp in the condensed band, 96 dp when wide).
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/bar/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/bar/expressive_icon_morph.dart';
import 'package:azurose/features/player/presentation/widgets/bar/player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/bar/player_overflow_menu.dart';
import 'package:azurose/features/player/presentation/widgets/bar/seek_bar.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The desktop player bar: left track block, centred transport column,
/// right actions (`MainAxisAlignment.end`).
class DesktopPlayerBar extends ConsumerWidget {
  const DesktopPlayerBar({
    required this.playback,
    required this.audio,
    this.platform = const PlatformState.empty(),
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
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final PlayerController controller = ref.read(playerControllerProvider);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final bool playing = playback.playing;
    final Track? track = playback.current;
    final bool canModifyLocal = track != null && track.isLocal;
    final bool liked = !canModifyLocal
        ? false
        : ref.watch(likedTrackProvider(track.key)).value ?? false;
    final VoidCallback? onMiniPlayer = PlayerOverflowMenu.miniPlayerToggleOf(
      context,
    );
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

    void showPlaylistPicker() {
      final Track? current = track;
      if (current == null) return;
      unawaited(
        showAddToPlaylist(context, ref, trackKeys: <String>[current.key]),
      );
    }

    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double width = constraints.maxWidth;
        final bool medium = width < 1000;
        final bool narrow = width < 760;
        final bool wide = width >= 1280;
        final bool showVolumeSlider = width >= 1140;
        final double padH = medium ? 12 : 20;
        final double columnGap = medium ? 10 : 12;
        final double usable = width - padH * 2 - columnGap * 2;
        final double centerW = width < 1100
            ? (usable * 0.30).clamp(220.0, 320.0).toDouble()
            : (usable * 0.34).clamp(320.0, 500.0).toDouble();
        final double rightGap = wide ? 6 : 4;
        final double volumeWidth = wide ? 96 : 80;
        final double rightBtnSize = wide ? 38 : 36;
        final double rightIconSize = wide ? 19 : 18;

        Widget iconButton(
          IconData icon,
          String tooltip,
          VoidCallback? onPressed, {
          bool selected = false,
          bool filledGlyph = false,
          double size = 40,
          double? iconSize,
          Color? restingColor,
        }) => IconButton(
          icon: Icon(
            icon,
            fill: (selected || filledGlyph) ? 1 : 0,
            size: iconSize ?? (size < 38 ? 20 : 22),
          ),
          tooltip: tooltip,
          isSelected: selected,
          onPressed: onPressed,
          style: IconButton.styleFrom(
            minimumSize: Size(size, size),
            maximumSize: Size(size, size),
            padding: EdgeInsets.zero,
            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
            backgroundColor: Colors.transparent,
            foregroundColor: selected
                ? scheme.primary
                : (restingColor ?? scheme.onSurfaceVariant),
          ),
        );

        final Widget transport = Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 8,
          children: <Widget>[
            if (!medium)
              iconButton(
                AzuroseIcons.shuffle,
                l10n.playerShuffle,
                () => controller.toggleShuffle().ignore(),
                selected: queue.shuffle,
              ),
            iconButton(
              AzuroseIcons.skipPrevious,
              l10n.playerPreviousTooltip,
              queue.canPrevious ? () => controller.previous().ignore() : null,
              filledGlyph: true,
              iconSize: 26,
              restingColor: scheme.onSurface,
            ),
            IconButton(
              icon: ExpressivePlayPauseIcon(playing: playing, size: 36),
              tooltip: playing
                  ? l10n.playerPauseTooltip
                  : l10n.playerPlayTooltip,
              onPressed: () => controller.togglePlayPause().ignore(),
              style: IconButton.styleFrom(
                minimumSize: const Size(48, 48),
                maximumSize: const Size(48, 48),
                padding: EdgeInsets.zero,
                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                backgroundColor: Colors.transparent,
                foregroundColor: scheme.onSurface,
                hoverColor: scheme.primary.withValues(alpha: 0.10),
                highlightColor: scheme.primary.withValues(alpha: 0.14),
              ),
            ),
            iconButton(
              AzuroseIcons.skipNext,
              l10n.playerNextTooltip,
              queue.canNext ? () => controller.next().ignore() : null,
              filledGlyph: true,
              iconSize: 26,
              restingColor: scheme.onSurface,
            ),
            if (!medium)
              iconButton(
                queue.repeat == RepeatMode.one
                    ? AzuroseIcons.repeatOne
                    : AzuroseIcons.repeat,
                l10n.playerRepeat,
                () => controller.cycleRepeat().ignore(),
                selected: queue.repeat != RepeatMode.off,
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
              SeekBar(
                controller: controller,
                trackKey: track?.key ?? '',
                durationS: playback.durationS,
                semanticLabel: l10n.playerSeek,
                compact: true,
              ),
            ],
          ),
        );

        final double volume = audioState.volume.clamp(0.0, 1.0).toDouble();
        final Widget mute = iconButton(
          audioState.muted || volume == 0
              ? AzuroseIcons.volumeOff
              : AzuroseIcons.volumeUp,
          audioState.muted ? l10n.playerUnmute : l10n.playerMute,
          () => controller.toggleMute().ignore(),
          size: rightBtnSize,
          iconSize: rightIconSize,
        );
        final Widget volumeCluster = Listener(
          behavior: HitTestBehavior.translucent,
          onPointerSignal: (PointerSignalEvent event) {
            if (event is! PointerScrollEvent) return;
            final double dy = event.scrollDelta.dy;
            if (dy == 0) return;
            GestureBinding.instance.pointerSignalResolver.register(event, (
              PointerSignalEvent _,
            ) {
              final double next = (volume + (dy < 0 ? 0.05 : -0.05))
                  .clamp(0.0, 1.0)
                  .toDouble();
              controller.setVolume(next).ignore();
            });
          },
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: rightGap,
            children: <Widget>[
              mute,
              if (showVolumeSlider)
                SizedBox(
                  width: volumeWidth,
                  height: 28,
                  child: SliderTheme(
                    data: Theme.of(context).sliderTheme.copyWith(
                      padding: EdgeInsets.zero,
                      activeTrackColor: audioState.muted
                          ? scheme.outline
                          : scheme.primary,
                      thumbColor: audioState.muted
                          ? scheme.outline
                          : scheme.primary,
                      thumbShape: const RoundSliderThumbShape(
                        enabledThumbRadius: 6,
                        disabledThumbRadius: 6,
                        elevation: 0,
                        pressedElevation: 0,
                      ),
                      overlayShape: const RoundSliderOverlayShape(
                        overlayRadius: 12,
                      ),
                    ),
                    child: Tooltip(
                      message:
                          '${l10n.playerVolume} ${(volume * 100).round()}%',
                      child: Slider(
                        value: volume,
                        semanticFormatterCallback: (double v) =>
                            '${l10n.playerVolume} ${(v * 100).round()}%',
                        onChanged: (double v) =>
                            controller.setVolume(v).ignore(),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        );

        final List<Widget> rightItems = <Widget>[
          volumeCluster,
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            child: Container(
              width: 1,
              height: 20,
              color: scheme.outlineVariant.withValues(alpha: 0.65),
            ),
          ),
          if (!medium)
            iconButton(
              AzuroseIcons.playlistAdd,
              l10n.actionAddToPlaylist,
              canModifyLocal ? showPlaylistPicker : null,
              size: rightBtnSize,
              iconSize: rightIconSize,
            ),
          if (!narrow)
            iconButton(
              AzuroseIcons.queueMusic,
              l10n.playerQueueTooltip,
              onQueuePressed,
              selected: queueActive,
              size: rightBtnSize,
              iconSize: rightIconSize,
            ),
          if (!medium)
            iconButton(
              AzuroseIcons.tune,
              l10n.playerAudio,
              () => showAudioPanel(context),
              size: rightBtnSize,
              iconSize: rightIconSize,
            ),
          if (onMiniPlayer != null && !medium)
            iconButton(
              AzuroseIcons.subtitles,
              l10n.playerMiniPlayerTooltip,
              onMiniPlayer,
              size: rightBtnSize,
              iconSize: rightIconSize,
            ),
          iconButton(
            AzuroseIcons.openInFull,
            l10n.playerFull,
            onCoverTap,
            size: rightBtnSize,
            iconSize: rightIconSize,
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
              onAddToPlaylist: canModifyLocal ? showPlaylistPicker : null,
              onAudio: () => showAudioPanel(context),
            ),
        ];

        final Widget right = Row(
          mainAxisAlignment: MainAxisAlignment.end,
          spacing: rightGap,
          children: rightItems,
        );

        final AzuroseMotion motion =
            Theme.of(context).extension<AzuroseMotion>() ??
            AzuroseMotion.expressive;
        return Material(
          color: scheme.surfaceContainer,
          animationDuration: motion.resolveDuration(
            context,
            motion.standardDuration,
          ),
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
                            if (track == null || track.isLocal) ...<Widget>[
                              const SizedBox(width: 4),
                              IconButton(
                                icon: ExpressiveHeartIcon(
                                  liked: liked,
                                  color: liked
                                      ? scheme.tertiary
                                      : scheme.onSurfaceVariant,
                                ),
                                isSelected: liked,
                                tooltip: liked
                                    ? l10n.actionRemoveFromFavorites
                                    : l10n.actionAddToFavorites,
                                onPressed: !canModifyLocal
                                    ? null
                                    : () => commands.toggleLikeTracks(<String>[
                                        track.key,
                                      ]).ignore(),
                                style: IconButton.styleFrom(
                                  minimumSize: const Size(40, 40),
                                  maximumSize: const Size(40, 40),
                                  padding: EdgeInsets.zero,
                                  tapTargetSize:
                                      MaterialTapTargetSize.shrinkWrap,
                                ),
                              ),
                            ],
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
