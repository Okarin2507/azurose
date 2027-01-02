/// The Compact/Medium full player (WP5.3, WP6.5, legacy Compose
/// `NowPlayingScreen.kt` layout):
///
/// - Center stage (`Expanded`) showing the large rounded album cover (or YTM
///   music video), `UpNextTab` in a crisp tonal card, `LyricsTab` in a crisp
///   tonal card, or `FullPlayerAudioSection` if `FullPlayerTab.audio` is
///   selected programmatically.
/// - A centred 3-segment M3 `SegmentedButton` (`Playing | Up next | Lyrics`)
///   directly below the center stage in easy thumb reach.
/// - Persistent, fixed-height bottom controls — left-aligned bold title +
///   artist + favourite heart, seek bar and expressive transport buttons —
///   kept identical in height across every tab so the center stage and tab bar
///   never shift size when switching tabs. Volume, output status and stream
///   specs live together in the O4 `AudioPanel` opened from the top-right
///   volume button.
library;

import 'dart:async';
import 'dart:math' as math;

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/sections/full_player_audio_section.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/player/presentation/widgets/bar/expressive_icon_morph.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/lyrics_tab.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/music_video_surface.dart';
import 'package:azurose/features/player/presentation/widgets/queue/up_next_tab.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/pane_switcher.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The compact route body: center stage, thumb switcher, persistent controls.
class FullPlayerCompactLayout extends ConsumerWidget {
  const FullPlayerCompactLayout({
    required this.playback,
    required this.queue,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.onClose,
    required this.onAudioPressed,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;

  /// Swipe down on the cover (§4.7): close the route.
  final VoidCallback onClose;

  /// The output chip and audio action: open the O4 audio sheet.
  final VoidCallback onAudioPressed;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final FullPlayerTab tab = ref.watch(fullPlayerProvider).tab;
    final Track? track = playback.current;
    final bool showVideoSurface = ref.watch(ytmVideoSurfaceVisibleProvider);
    final bool liked = track == null
        ? false
        : ref.watch(likedTrackProvider(track.key)).value ?? false;

    void onLikePressed() {
      final Track? current = track;
      if (current == null) {
        return;
      }
      ref.read(catalogueCommandsProvider).toggleLikeTracks(<String>[
        current.key,
      ]).ignore();
    }

    return SafeArea(
      top: false,
      child: LayoutBuilder(
        builder: (BuildContext context, BoxConstraints constraints) {
          final bool compact =
              constraints.maxHeight < 640 ||
              constraints.maxWidth < 370 ||
              MediaQuery.textScalerOf(context).scale(1) > 1.35;
          if (track == null) {
            return StateMessage(
              icon: AzuroseIcons.musicNote,
              title: l10n.playerNothingPlaying,
              body: l10n.playerNothingPlayingBody,
            );
          }
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Expanded(
                child: _CenterStage(
                  tab: tab,
                  track: track,
                  audio: audio,
                  platform: platform,
                  coverPath: coverPath,
                  playing: playback.playing,
                  showVideoSurface: showVideoSurface,
                  onClose: onClose,
                  onAudioPressed: onAudioPressed,
                  onSwipePrevious: () =>
                      ref.read(playerControllerProvider).previous().ignore(),
                  onSwipeNext: () =>
                      ref.read(playerControllerProvider).next().ignore(),
                ),
              ),
              Padding(
                padding: EdgeInsets.fromLTRB(
                  20,
                  compact ? 6 : 10,
                  20,
                  compact ? 4 : 8,
                ),
                child: Center(
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 340),
                    child: SizedBox(
                      width: double.infinity,
                      child: SegmentedButton<FullPlayerTab>(
                        showSelectedIcon: false,
                        emptySelectionAllowed: tab == FullPlayerTab.audio,
                        style: SegmentedButton.styleFrom(
                          visualDensity: VisualDensity.compact,
                          side: BorderSide(
                            color: Theme.of(context).colorScheme.outlineVariant
                                .withValues(alpha: 0.35),
                          ),
                          backgroundColor: Theme.of(context)
                              .colorScheme
                              .surfaceContainerHigh
                              .withValues(alpha: 0.55),
                        ),
                        segments: <ButtonSegment<FullPlayerTab>>[
                          ButtonSegment<FullPlayerTab>(
                            value: FullPlayerTab.playing,
                            label: Text(
                              l10n.playerTabPlaying,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                          ButtonSegment<FullPlayerTab>(
                            value: FullPlayerTab.upNext,
                            label: Text(
                              l10n.paneUpNext,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                          ButtonSegment<FullPlayerTab>(
                            value: FullPlayerTab.lyrics,
                            label: Text(
                              l10n.paneLyrics,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                        ],
                        selected: tab == FullPlayerTab.audio
                            ? const <FullPlayerTab>{}
                            : <FullPlayerTab>{tab},
                        onSelectionChanged: (Set<FullPlayerTab> next) {
                          if (next.isNotEmpty) {
                            ref
                                .read(fullPlayerProvider.notifier)
                                .selectTab(next.first);
                          }
                        },
                      ),
                    ),
                  ),
                ),
              ),
              _CompactBottomControls(
                track: track,
                playback: playback,
                queue: queue,
                audio: audio,
                liked: liked,
                compact: compact,
                onLikePressed: onLikePressed,
              ),
            ],
          );
        },
      ),
    );
  }
}

/// Center stage holding Cover/Video, Up next card, Lyrics card or Audio card.
class _CenterStage extends StatefulWidget {
  const _CenterStage({
    required this.tab,
    required this.track,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.playing,
    required this.showVideoSurface,
    required this.onClose,
    required this.onAudioPressed,
    required this.onSwipePrevious,
    required this.onSwipeNext,
  });

  final FullPlayerTab tab;
  final Track track;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;
  final bool playing;
  final bool showVideoSurface;
  final VoidCallback onClose;
  final VoidCallback onAudioPressed;
  final VoidCallback onSwipePrevious;
  final VoidCallback onSwipeNext;

  @override
  State<_CenterStage> createState() => _CenterStageState();
}

class _CenterStageState extends State<_CenterStage> {
  int _direction = 0;

  @override
  void didUpdateWidget(covariant _CenterStage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.tab != widget.tab) {
      _direction = widget.tab.index > oldWidget.tab.index ? 1 : -1;
    }
  }

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Widget stageChild;
    if (widget.tab == FullPlayerTab.playing) {
      stageChild = LayoutBuilder(
        key: const ValueKey<FullPlayerTab>(FullPlayerTab.playing),
        builder: (BuildContext context, BoxConstraints constraints) {
          final double maxSide = math.min(
            constraints.maxWidth - 40,
            constraints.maxHeight - 12,
          );
          final double extent = maxSide.clamp(120.0, 360.0);
          return Center(
            child: widget.showVideoSurface
                ? MusicVideoSurface(
                    coverPath: widget.coverPath,
                    coverLetter: widget.track.album,
                    coverSemanticLabel: widget.track.title,
                    extent: extent,
                    cornerRadius: 20,
                    onSwipePrevious: widget.onSwipePrevious,
                    onSwipeNext: widget.onSwipeNext,
                    // Parent CompactPlayerSurface handles interactive drag-to-dismiss.
                    onSwipeDown: null,
                  )
                : FullPlayerCover(
                    coverPath: widget.coverPath,
                    coverLetter: widget.track.album,
                    coverSemanticLabel: widget.track.title,
                    extent: extent,
                    cornerRadius: 20,
                    playing: widget.playing,
                    onSwipePrevious: widget.onSwipePrevious,
                    onSwipeNext: widget.onSwipeNext,
                    onSwipeDown: null,
                  ),
          );
        },
      );
    } else {
      final Widget body = switch (widget.tab) {
        FullPlayerTab.playing => const SizedBox.shrink(),
        FullPlayerTab.upNext => const UpNextTab(swipeToDismiss: true),
        FullPlayerTab.lyrics => const LyricsTab(),
        FullPlayerTab.audio => FullPlayerAudioSection(
          audio: widget.audio,
          platform: widget.platform,
          track: widget.track,
          onOutputPressed: widget.onAudioPressed,
        ),
      };
      stageChild = Padding(
        key: ValueKey<FullPlayerTab>(widget.tab),
        padding: const EdgeInsets.fromLTRB(16, 4, 16, 4),
        child: Material(
          color: scheme.surfaceContainerHigh.withValues(alpha: 0.84),
          shape: RoundedRectangleBorder(
            side: BorderSide(
              color: scheme.outlineVariant.withValues(alpha: 0.6),
            ),
            borderRadius: BorderRadius.circular(18),
          ),
          clipBehavior: Clip.antiAlias,
          child: body,
        ),
      );
    }
    return PaneSwitcher(direction: _direction, child: stageChild);
  }
}

/// Persistent Compose-style bottom block: title/artist/heart, seek, and
/// expressive transport buttons. Keeps a fixed height across tabs so switching
/// between Playing, Up next and Lyrics never resizes the center stage or tabs.
class _CompactBottomControls extends StatelessWidget {
  const _CompactBottomControls({
    required this.track,
    required this.playback,
    required this.queue,
    required this.audio,
    required this.liked,
    required this.compact,
    required this.onLikePressed,
  });

  final Track track;
  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final bool liked;
  final bool compact;
  final VoidCallback onLikePressed;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Padding(
          padding: EdgeInsets.fromLTRB(20, compact ? 4 : 8, 12, 4),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: <Widget>[
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    Text(
                      track.title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: (compact ? text.titleLarge : text.headlineSmall)
                          ?.copyWith(fontWeight: FontWeight.w700),
                    ),
                    if (track.artist.isNotEmpty) ...<Widget>[
                      const SizedBox(height: 2),
                      Text(
                        track.artist,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: (compact ? text.bodyMedium : text.bodyLarge)
                            ?.copyWith(color: scheme.onSurfaceVariant),
                      ),
                    ],
                  ],
                ),
              ),
              if (track.isLocal)
                IconButton(
                  icon: ExpressiveHeartIcon(
                    liked: liked,
                    color: liked ? scheme.tertiary : scheme.onSurfaceVariant,
                  ),
                  isSelected: liked,
                  tooltip: liked
                      ? l10n.actionRemoveFromFavorites
                      : l10n.actionAddToFavorites,
                  onPressed: onLikePressed,
                ),
            ],
          ),
        ),
        FullPlayerTransportSection(
          playback: playback,
          queue: queue,
          audio: audio,
          showVolume: false,
          compact: compact,
        ),
      ],
    );
  }
}
