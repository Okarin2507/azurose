/// The wide full player (WP5.3, WP5.19b): a content-area layer.
///
/// The rail and title bar stay (UX-D7); the shell hides the player bar
/// while this shows. WP5.19b replaces the old three-band layout with one
/// cohesive centred block, after the legacy iced fullscreen:
/// - an immersive backdrop: blurred cover + dark scrim, or the tonal
///   gradient (`FullPlayerBackdrop`);
/// - a minimal header: close left, centred kicker + album, mute / audio /
///   overflow right (`FullPlayerHeader`);
/// - one block (`maxWidth 1120`): the square cover left and, flush with
///   it, the head block (`FullPlayerHeadSection`) over the glass tabs
///   (`FullPlayerGlassTabs`).
///
/// `blockH` is computed from the available width and height and clamped
/// (300–560 dp, never taller than the space) so short windows such as
/// 1100×650 and 1280×720 never overflow: the glass card is the flexible
/// part, and the head block is height-capped (scrollable past the cap)
/// so a two-line title with both chips and the playback-failed banner
/// still fits a 1000×560 window. Below the minimum block height the
/// layout falls back to the stacked form. Below 1000 dp the cover
/// shrinks and the tabs move under it, with the transport section
/// pinned at the bottom as before. The compact route
/// (`FullPlayerCompactLayout`) is untouched.
library;

import 'dart:async';
import 'dart:math' as math;

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/application/video_texture_controller.dart';
import 'package:azurose/features/player/application/ytm_video_panel_controller.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_stacked_layout.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_video_layout.dart';
import 'package:azurose/features/player/presentation/sections/full_player_head_section.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_backdrop.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_glass_tabs.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_header.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The wide layer body: backdrop, header, one centred block.
class FullPlayerWideLayout extends ConsumerWidget {
  const FullPlayerWideLayout({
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
  final VoidCallback onClose;
  final VoidCallback onAudioPressed;

  /// The block's maximum total width (matching legacy iced 1160).
  static const double _maxBlockWidth = 1160;

  /// The block height's limits: never below the head block plus a usable
  /// glass card, matching the legacy iced 560–580 dp cap.
  static const double _minBlockHeight = 300;
  static const double _maxBlockHeight = 560;

  /// The least height the glass card keeps (its tab bar plus a usable
  /// tab body) when the head block is height-capped in a short block.
  static const double _minGlassHeight = 144;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Track? track = playback.current;
    final bool stacked = MediaQuery.sizeOf(context).width < 1000;
    final YtmVideoInfo video = ref.watch(
      projectionProvider.select((ProjectionState state) => state.ytmVideo),
    );
    final bool showVideoToggle =
        video.available || video.shown || video.loading;
    final bool videoMode = video.shown || video.loading;
    final bool videoPanelHidden = videoMode
        ? ref.watch(
            ytmVideoPanelProvider.select((YtmVideoPanelState s) => s.hidden),
          )
        : false;
    // The blurred-cover backdrop only while animations run; the app folds
    // its animations setting and the power tier into `disableAnimations`,
    // so this one check is the whole gate (WP5.19b).
    final bool blurBackdrop =
        coverPath != null &&
        coverPath!.isNotEmpty &&
        !MediaQuery.disableAnimationsOf(context);
    // Foreground over the dark scrim; null keeps the scheme roles on the
    // tonal gradient fallback.
    final Color? mediaForeground = blurBackdrop ? Colors.white : null;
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

    return Stack(
      children: <Widget>[
        Positioned.fill(
          child: FullPlayerBackdrop(
            coverPath: coverPath,
            track: track,
            blurBackdrop: blurBackdrop,
          ),
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            FullPlayerHeader(
              track: track,
              mediaForeground: mediaForeground,
              muted: audio.muted,
              volume: audio.volume,
              onClose: onClose,
              onMutePressed: () =>
                  ref.read(playerControllerProvider).toggleMute().ignore(),
              onVolumeChanged: (double v) =>
                  ref.read(playerControllerProvider).setVolume(v).ignore(),
              onAudioPressed: onAudioPressed,
              showVideoToggle: showVideoToggle,
              videoActive: videoMode,
              showPanelToggle: videoMode,
              videoPanelShown: !videoPanelHidden,
              onVideoModeChanged: (bool on) => unawaited(
                ref
                    .read(videoTextureControllerProvider.notifier)
                    .setVideoActive(on),
              ),
              onToggleVideoPanel: () => unawaited(
                ref.read(ytmVideoPanelProvider.notifier).togglePanel(),
              ),
            ),
            Expanded(
              child: track == null
                  ? StateMessage(
                      icon: AzuroseIcons.musicNote,
                      title: l10n.playerNothingPlaying,
                      body: l10n.playerNothingPlayingBody,
                    )
                  : videoMode
                  ? FullPlayerVideoLayout(
                      playback: playback,
                      queue: queue,
                      audio: audio,
                      platform: platform,
                      coverPath: coverPath,
                      track: track,
                      liked: liked,
                      mediaForeground: mediaForeground,
                      onLikePressed: onLikePressed,
                      onAudioPressed: onAudioPressed,
                      onTogglePanel: () => unawaited(
                        ref.read(ytmVideoPanelProvider.notifier).togglePanel(),
                      ),
                    )
                  : stacked
                  ? _stacked(
                      context,
                      track,
                      mediaForeground,
                      liked,
                      onLikePressed,
                    )
                  : _block(
                      context,
                      track,
                      mediaForeground,
                      liked,
                      onLikePressed,
                    ),
            ),
          ],
        ),
      ],
    );
  }

  /// The one-block wide layout: cover and right column flush at `blockH`.
  Widget _block(
    BuildContext context,
    Track track,
    Color? mediaForeground,
    bool liked,
    VoidCallback onLikePressed,
  ) {
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double availW = constraints.maxWidth;
        final double availH = constraints.maxHeight;
        final double gap = availH < 560 ? 24 : 36;
        final double totalW = math
            .min(availW - 48, _maxBlockWidth)
            .clamp(280.0, _maxBlockWidth)
            .toDouble();
        final double byWidth = (totalW - gap) * 0.48;
        // Never negative: a window shorter than the block's own padding
        // must not hand a negative height to the clamps below.
        final double byHeight = math.max(0.0, availH - 32);
        double blockH = math.min(byWidth, byHeight);
        // At least the minimum block (head + usable glass) unless the
        // window itself is shorter; never taller than the space or the cap.
        blockH = math.max(blockH, math.min(_minBlockHeight, byHeight));
        blockH = math.min(blockH, math.min(_maxBlockHeight, byHeight));
        final double rightW = totalW - blockH - gap;
        final bool compact = blockH < 430;
        // Too short for the one-block form (or too narrow for its right
        // column): the stacked form's flow layout (cover row, flexible
        // tabs, pinned transport) keeps every part on screen instead.
        if (blockH < _minBlockHeight || rightW < 240) {
          return _stacked(
            context,
            track,
            mediaForeground,
            liked,
            onLikePressed,
          );
        }
        final double spacerH = compact ? 8 : 12;
        // The head block may not starve the glass card: cap it at the
        // block height minus the spacer and the minimum glass height,
        // scrolling past the cap rather than overflowing the column
        // (a two-line title, both chips and the failed banner in a
        // short window). The shrink-wrapped list keeps the cap
        // invisible whenever the head block fits, the common case.
        final double maxHeadH = math.max(
          0.0,
          blockH - spacerH - _minGlassHeight,
        );
        return Padding(
          padding: const EdgeInsets.fromLTRB(24, 16, 24, 16),
          child: Center(
            child: SizedBox(
              width: totalW,
              height: blockH,
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  FullPlayerCover(
                    coverPath: coverPath,
                    coverLetter: track.album,
                    coverSemanticLabel: track.title,
                    extent: blockH,
                    cornerRadius: 20,
                    playing: playback.playing,
                  ),
                  SizedBox(width: gap),
                  SizedBox(
                    width: rightW,
                    height: blockH,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: <Widget>[
                        ConstrainedBox(
                          constraints: BoxConstraints(maxHeight: maxHeadH),
                          child: ListView(
                            shrinkWrap: true,
                            padding: EdgeInsets.zero,
                            children: <Widget>[
                              FullPlayerHeadSection(
                                track: track,
                                platform: platform,
                                audio: audio,
                                playback: playback,
                                queue: queue,
                                mediaForeground: mediaForeground,
                                liked: liked,
                                compact: compact,
                                onLikePressed: onLikePressed,
                                onAudioPressed: onAudioPressed,
                              ),
                            ],
                          ),
                        ),
                        SizedBox(height: spacerH),
                        Expanded(
                          child: FullPlayerGlassTabs(
                            onDarkBackdrop: mediaForeground != null,
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  /// The stacked form (840–999 dp, and the short-block fallback).
  Widget _stacked(
    BuildContext context,
    Track track,
    Color? mediaForeground,
    bool liked,
    VoidCallback onLikePressed,
  ) {
    return FullPlayerStackedLayout(
      playback: playback,
      queue: queue,
      audio: audio,
      platform: platform,
      coverPath: coverPath,
      track: track,
      mediaForeground: mediaForeground,
      liked: liked,
      onLikePressed: onLikePressed,
      onAudioPressed: onAudioPressed,
    );
  }
}
