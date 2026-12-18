/// The compact mini player (UX_SPEC §2.4 rule 5, Compose `MiniBar.kt`,
/// WP6.5): a 64 dp tonal surface above the `NavigationBar`.
///
/// Cover, title and artist (with the Bit-perfect / Direct output suffix,
/// UX-D6), a favourite heart hidden below 360 dp, play/pause and next over a
/// thin top-edge progress line. The progress line listens to the position
/// `ValueNotifier` inside a local `ValueListenableBuilder` (rubric §7.3 rule 4),
/// so ticks never rebuild the bar. Tap or swipe up opens `/player`; horizontal
/// swipes skip next/previous.
library;

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/player_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The compact mini player (shown below 600 dp).
class CompactMiniPlayer extends ConsumerWidget {
  const CompactMiniPlayer({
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

  /// Minimum width that still fits the favourite heart (UX_SPEC §2.4(5)).
  static const double heartMinWidth = 360;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final Track? track = playback.current;
    if (track == null) {
      return const SizedBox.shrink();
    }
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final bool playing = playback.playing;
    // §2.4 rule 5: the artist line carries the output state — and "Bit-perfect"
    // is only said for a Perfect verdict (a lossy direct stream reads Direct).
    final BitPerfect kind =
        platform.directStatus?.bitPerfectKind ??
        audio?.bitPerfectKind ??
        BitPerfect.unknown;
    final String artistLine = switch (kind) {
      BitPerfect.perfect => l10n.playerArtistBitPerfect(track.artist),
      BitPerfect.direct => l10n.playerArtistDirect(track.artist),
      _ => track.artist,
    };
    final bool showHeart =
        track.isLocal && MediaQuery.sizeOf(context).width >= heartMinWidth;
    final ValueNotifier<double> position = ref.watch(playbackPositionProvider);
    final double durationS = playback.durationS;

    return SizedBox(
      height: PlayerBar.miniHeight,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onCoverTap,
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
        child: Column(
          children: <Widget>[
            RepaintBoundary(
              child: ValueListenableBuilder<double>(
                valueListenable: position,
                builder: (BuildContext context, double value, Widget? _) =>
                    LinearProgressIndicator(
                      value: durationS <= 0
                          ? 0
                          : (value / durationS).clamp(0.0, 1.0).toDouble(),
                      minHeight: 3,
                      color: scheme.primary,
                      backgroundColor: scheme.surfaceContainerHighest,
                    ),
              ),
            ),
            Expanded(
              child: Padding(
                padding: const EdgeInsets.fromLTRB(12, 0, 4, 0),
                child: Row(
                  children: <Widget>[
                    SizedBox.square(
                      dimension: 40,
                      child: CoverImage(
                        path: coverPath,
                        letter: track.album,
                        semanticLabel: track.album,
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: MediaQuery.withClampedTextScaling(
                        maxScaleFactor: 1.25,
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: <Widget>[
                            Text(
                              track.title,
                              maxLines: 1,
                              softWrap: false,
                              overflow: TextOverflow.ellipsis,
                              style: text.titleSmall?.copyWith(
                                color: scheme.onSurface,
                              ),
                            ),
                            Text(
                              artistLine,
                              maxLines: 1,
                              softWrap: false,
                              overflow: TextOverflow.ellipsis,
                              style: text.bodySmall?.copyWith(
                                color: scheme.onSurfaceVariant,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                    if (showHeart) _MiniHeart(trackKey: track.key),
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
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// The compact bar's favourite toggle (local tracks, 360 dp and wider).
class _MiniHeart extends ConsumerWidget {
  const _MiniHeart({required this.trackKey});

  final String trackKey;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool liked = ref.watch(likedTrackProvider(trackKey)).value ?? false;
    return IconButton(
      icon: Icon(
        AzuroseIcons.favorite,
        fill: liked ? 1 : 0,
        color: liked ? scheme.tertiary : scheme.onSurfaceVariant,
      ),
      isSelected: liked,
      tooltip: liked
          ? l10n.actionRemoveFromFavorites
          : l10n.actionAddToFavorites,
      onPressed: () => ref
          .read(catalogueCommandsProvider)
          .toggleLikeTracks(<String>[trackKey])
          .ignore(),
    );
  }
}
