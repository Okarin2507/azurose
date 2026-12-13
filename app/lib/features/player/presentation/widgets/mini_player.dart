/// The compact mini player (UX_SPEC §2.4 rule 5, WP5.1).
///
/// Feature-private: the player bar imports it directly; it is not part of the
/// player barrel. Split out of `player_bar.dart` (review WP5.1 Nit 2).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/player_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The compact mini player (UX_SPEC §2.4 rule 5): cover, title and artist
/// (with the output state appended), play/pause and next over a thin
/// progress line; tap or swipe up expands, horizontal swipes skip.
class MiniPlayer extends ConsumerWidget {
  const MiniPlayer({
    required this.playback,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.onCoverTap,
    super.key,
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
            controller.previous().ignore();
          } else if (velocity < -300) {
            controller.next().ignore();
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
              onPressed: () => controller.togglePlayPause().ignore(),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipNext),
              tooltip: l10n.playerNextTooltip,
              onPressed: () => controller.next().ignore(),
            ),
            const SizedBox(width: 4),
          ],
        ),
      ),
    );
  }
}
