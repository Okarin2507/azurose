/// The stacked wide full player (WP5.19b): the 840–999 dp form, and
/// the one-block layout's short-height fallback.
///
/// Cover and title block on one row (the head section without its
/// transport, so the favourite heart and both chips stay present),
/// the glass tab card under it taking the flexible height, and the
/// shared transport pinned at the bottom — in the on-media foreground
/// over the blurred backdrop, volume controls included (WP5.19b r1).
/// Split out of `full_player_wide_layout.dart` (WP5.19b r1, §3.8
/// file-size rule).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/sections/full_player_head_section.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/music_video_surface.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_glass_tabs.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Cover row, flexible glass tabs, pinned transport.
class FullPlayerStackedLayout extends ConsumerWidget {
  const FullPlayerStackedLayout({
    required this.playback,
    required this.queue,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.track,
    required this.liked,
    required this.onLikePressed,
    required this.onAudioPressed,
    this.mediaForeground,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;
  final Track track;
  final bool liked;

  /// On-media foreground over the dark scrim; null on the tonal
  /// gradient fallback, where the scheme roles apply.
  final Color? mediaForeground;

  /// Toggles the favourite (the wide layout owns the command call).
  final VoidCallback onLikePressed;

  /// Opens the audio panel (the output chip).
  final VoidCallback onAudioPressed;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final bool showVideoSurface = ref.watch(ytmVideoSurfaceVisibleProvider);
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        // Short windows (900×500, fix 8): shrink the cover with the
        // height so the tabs keep a usable height instead of the column
        // overflowing.
        final double extent = constraints.hasBoundedHeight
            ? (constraints.maxHeight * 0.3).clamp(88.0, 160.0).toDouble()
            : 160.0;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 8, 24, 4),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  if (showVideoSurface)
                    MusicVideoSurface(
                      coverPath: coverPath,
                      coverLetter: track.album,
                      coverSemanticLabel: track.title,
                      extent: extent,
                    )
                  else
                    FullPlayerCover(
                      coverPath: coverPath,
                      coverLetter: track.album,
                      coverSemanticLabel: track.title,
                      extent: extent,
                      playing: playback.playing,
                    ),
                  const SizedBox(width: 16),
                  Expanded(
                    child: FullPlayerHeadSection(
                      track: track,
                      platform: platform,
                      audio: audio,
                      mediaForeground: mediaForeground,
                      liked: liked,
                      includeTransport: false,
                      onLikePressed: onLikePressed,
                      onAudioPressed: onAudioPressed,
                    ),
                  ),
                ],
              ),
            ),
            Expanded(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 24),
                child: FullPlayerGlassTabs(
                  onDarkBackdrop: mediaForeground != null,
                ),
              ),
            ),
            // Below 1000 dp there is no head block to carry the
            // transport, so the shared section stays pinned here.
            FullPlayerTransportSection(
              playback: playback,
              queue: queue,
              audio: audio,
              showVolume: false,
              foregroundColor: mediaForeground,
            ),
          ],
        );
      },
    );
  }
}
