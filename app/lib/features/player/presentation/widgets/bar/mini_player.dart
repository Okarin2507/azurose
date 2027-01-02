/// The compact mini player (UX_SPEC §2.4 rule 5, Compose `MiniBar.kt`,
/// WP6.5/WP6.10): a floating rounded tonal card above the `NavigationBar`.
///
/// Cover, title and artist (with the Bit-perfect / Direct output suffix,
/// UX-D6), a favourite heart hidden below 360 dp, next and play/pause over a
/// thin bottom-edge progress line tucked inside the clipped card (matching
/// legacy `MiniBar.kt`). The progress line listens to the position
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
import 'package:azurose/features/player/presentation/widgets/bar/expressive_icon_morph.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The compact mini player (shown below 600 dp).
class CompactMiniPlayer extends ConsumerWidget {
  const CompactMiniPlayer({
    required this.playback,
    required this.audio,
    this.platform = const PlatformState.empty(),
    this.directBitPerfectKind,
    required this.coverPath,
    required this.onCoverTap,
    super.key,
  });

  final PlaybackState playback;
  final AudioState? audio;
  final PlatformState platform;
  final BitPerfect? directBitPerfectKind;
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
        directBitPerfectKind ??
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

    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 6, 12, 6),
      child: Material(
        color: scheme.surfaceContainerHigh,
        animationDuration: motion.resolveDuration(
          context,
          motion.standardDuration,
        ),
        elevation: 0,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
        clipBehavior: Clip.antiAlias,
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
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 8, 8, 8),
                child: Row(
                  children: <Widget>[
                    ClipRRect(
                      borderRadius: BorderRadius.circular(10),
                      child: SizedBox.square(
                        dimension: 48,
                        child: CoverImage(
                          path: coverPath,
                          letter: track.album,
                          semanticLabel: track.album,
                          decodeExtent: 48,
                        ),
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
                                fontWeight: FontWeight.w600,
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
                      icon: const Icon(AzuroseIcons.skipNext),
                      tooltip: l10n.playerNextTooltip,
                      onPressed: () => controller.next().ignore(),
                    ),
                    IconButton(
                      icon: ExpressivePlayPauseIcon(playing: playing, size: 28),
                      style: IconButton.styleFrom(
                        backgroundColor: Colors.transparent,
                        foregroundColor: scheme.onSurface,
                      ),
                      tooltip: playing
                          ? l10n.playerPauseTooltip
                          : l10n.playerPlayTooltip,
                      onPressed: () => controller.togglePlayPause().ignore(),
                    ),
                  ],
                ),
              ),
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
                        borderRadius: BorderRadius.zero,
                        trackGap: 0,
                        stopIndicatorColor: Colors.transparent,
                      ),
                ),
              ),
            ],
          ),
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
      icon: ExpressiveHeartIcon(
        liked: liked,
        color: liked ? scheme.tertiary : scheme.onSurfaceVariant,
      ),
      isSelected: liked,
      tooltip: liked
          ? l10n.actionRemoveFromFavorites
          : l10n.actionAddToFavorites,
      onPressed: () => ref.read(catalogueCommandsProvider).toggleLikeTracks(
        <String>[trackKey],
      ).ignore(),
    );
  }
}
