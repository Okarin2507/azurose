/// The wide full player (WP5.3, WP5.19b): a content-area layer.
///
/// The rail and title bar stay (UX-D7); the shell hides the player bar
/// while this shows. WP5.19b replaces the old three-band layout (cover
/// column, tab column, detached bottom transport) with one cohesive
/// centred block, after the legacy iced fullscreen:
/// - an immersive backdrop: the blurred cover under a dark scrim when a
///   cover exists and animations are on, otherwise a tonal gradient from
///   the scheme's `primaryContainer` to its surface;
/// - a minimal header: keyboard-arrow-down close on the left, the centred
///   "Now playing" kicker and album title, and mute / audio / overflow on
///   the right;
/// - one block (`maxWidth 1120`), centred both ways: the square cover on
///   the left and, flush with it at exactly the same height, the head
///   block (title, artist, like, spec/output chips, seek and transport)
///   over the translucent glass card holding the "Up next | Lyrics" tabs.
///
/// `blockH` is computed from the available width and height and clamped
/// (240–560 dp, never taller than the space) so short windows such as
/// 1100×650 and 1280×720 never overflow: the glass card is the flexible
/// part. Below 1000 dp the cover shrinks and the tabs move under it, with
/// the transport section pinned at the bottom as before. The compact
/// route (`FullPlayerCompactLayout`) is untouched.
library;

import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show ImageFilter;

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_actions.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_tabs.dart';
import 'package:azurose/features/player/presentation/widgets/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/stream_spec_chip.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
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

  /// The block's maximum total width (WP5.19b; legacy used 1160).
  static const double _maxBlockWidth = 1120;

  /// The block height's limits: never below the head block plus a usable
  /// glass card, never above the legacy 560 dp cap.
  static const double _minBlockHeight = 300;
  static const double _maxBlockHeight = 560;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Track? track = playback.current;
    final bool stacked = MediaQuery.sizeOf(context).width < 1000;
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

    return Stack(
      children: <Widget>[
        Positioned.fill(child: _backdrop(context, track, blurBackdrop)),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            _header(context, ref, l10n, track, mediaForeground),
            Expanded(
              child: track == null
                  ? StateMessage(
                      icon: AzuroseIcons.musicNote,
                      title: l10n.playerNothingPlaying,
                      body: l10n.playerNothingPlayingBody,
                    )
                  : stacked
                  ? _stacked(context, l10n, track)
                  : _block(context, ref, l10n, track, mediaForeground, liked),
            ),
          ],
        ),
      ],
    );
  }

  /// The immersive backdrop: blurred cover + scrim, or the tonal gradient.
  Widget _backdrop(BuildContext context, Track? track, bool blurBackdrop) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    if (!blurBackdrop) {
      return DecoratedBox(
        decoration: BoxDecoration(
          gradient: RadialGradient(
            center: const Alignment(-0.35, -0.45),
            radius: 1.35,
            colors: <Color>[scheme.primaryContainer, scheme.surface],
          ),
        ),
      );
    }
    // One static painted layer: the boundary keeps rebuilds (position
    // ticks, tab switches) from repainting the blur.
    return RepaintBoundary(
      child: Stack(
        fit: StackFit.expand,
        children: <Widget>[
          ImageFiltered(
            imageFilter: ImageFilter.blur(sigmaX: 28, sigmaY: 28),
            child: CoverImage(path: coverPath, letter: track?.album),
          ),
          ColoredBox(color: Colors.black.withValues(alpha: 0.56)),
        ],
      ),
    );
  }

  /// Minimal header: close left, centred kicker + album, actions right.
  /// Both sides are the same fixed width so the centre text is centred.
  Widget _header(
    BuildContext context,
    WidgetRef ref,
    AppLocalizations l10n,
    Track? track,
    Color? mediaForeground,
  ) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Color variant =
        mediaForeground?.withValues(alpha: 0.78) ?? scheme.onSurfaceVariant;
    const double sideWidth = 152;
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 8, 8, 0),
      child: Row(
        children: <Widget>[
          SizedBox(
            width: sideWidth,
            child: Align(
              alignment: Alignment.centerLeft,
              child: IconButton(
                icon: Icon(
                  AzuroseIcons.keyboardArrowDown,
                  color: mediaForeground,
                ),
                tooltip: l10n.playerCloseFull,
                onPressed: onClose,
              ),
            ),
          ),
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Text(
                  l10n.queueNowPlaying,
                  textAlign: TextAlign.center,
                  style: text.labelMedium?.copyWith(color: variant),
                ),
                if (track != null && track.album.isNotEmpty)
                  Text(
                    track.album,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    textAlign: TextAlign.center,
                    style: text.titleSmall?.copyWith(color: mediaForeground),
                  ),
              ],
            ),
          ),
          SizedBox(
            width: sideWidth,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.end,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                IconButton(
                  icon: Icon(
                    audio.muted || audio.volume == 0
                        ? AzuroseIcons.volumeOff
                        : AzuroseIcons.volumeUp,
                    fill: 1,
                    color: mediaForeground,
                  ),
                  tooltip: audio.muted ? l10n.playerUnmute : l10n.playerMute,
                  onPressed: () =>
                      ref.read(playerControllerProvider).toggleMute().ignore(),
                ),
                IconButton(
                  icon: Icon(AzuroseIcons.tune, color: mediaForeground),
                  tooltip: l10n.playerAudio,
                  onPressed: onAudioPressed,
                ),
                if (track != null)
                  FullPlayerActions(track: track, primaryActions: false),
              ],
            ),
          ),
        ],
      ),
    );
  }

  /// The one-block wide layout: cover and right column flush at `blockH`.
  Widget _block(
    BuildContext context,
    WidgetRef ref,
    AppLocalizations l10n,
    Track track,
    Color? mediaForeground,
    bool liked,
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
        final double byHeight = availH - 32;
        double blockH = math.min(byWidth, byHeight);
        // At least the minimum block (head + usable glass) unless the
        // window itself is shorter; never taller than the space or the cap.
        blockH = math.max(blockH, math.min(_minBlockHeight, byHeight));
        blockH = math.min(blockH, math.min(_maxBlockHeight, byHeight));
        final double rightW = totalW - blockH - gap;
        final bool compact = blockH < 430;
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
                    cornerRadius: 16,
                  ),
                  SizedBox(width: gap),
                  SizedBox(
                    width: rightW,
                    height: blockH,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: <Widget>[
                        _headBlock(
                          context,
                          ref,
                          l10n,
                          track,
                          mediaForeground,
                          liked,
                          compact,
                        ),
                        SizedBox(height: compact ? 8 : 12),
                        Expanded(child: _glassTabs(context)),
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

  /// The head block: title/artist/like, chips, seek and transport.
  Widget _headBlock(
    BuildContext context,
    WidgetRef ref,
    AppLocalizations l10n,
    Track track,
    Color? mediaForeground,
    bool liked,
    bool compact,
  ) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Color variant =
        mediaForeground?.withValues(alpha: 0.78) ?? scheme.onSurfaceVariant;
    final String? spec = specChipLabel(l10n, track, platform.streamInfo);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    track.title,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: (compact ? text.titleLarge : text.headlineSmall)
                        ?.copyWith(color: mediaForeground),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    track.album.isEmpty
                        ? track.artist
                        : l10n.playerArtistAlbum(track.artist, track.album),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodyLarge?.copyWith(color: variant),
                  ),
                ],
              ),
            ),
            IconButton(
              icon: Icon(
                AzuroseIcons.favorite,
                fill: liked ? 1 : 0,
                color: liked ? scheme.tertiary : mediaForeground,
              ),
              isSelected: liked,
              tooltip: liked
                  ? l10n.actionRemoveFromFavorites
                  : l10n.actionAddToFavorites,
              onPressed: () => ref
                  .read(catalogueCommandsProvider)
                  .toggleLikeTracks(<String>[track.key])
                  .ignore(),
            ),
          ],
        ),
        const SizedBox(height: 12),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: <Widget>[
            StreamSpecChip(label: spec),
            OutputChip(
              status: platform.directStatus,
              audioKind: audio.bitPerfectKind,
              streamInfo: platform.streamInfo,
              onPressed: onAudioPressed,
            ),
          ],
        ),
        const SizedBox(height: 4),
        FullPlayerTransportSection(
          playback: playback,
          queue: queue,
          audio: audio,
          embedded: true,
          foregroundColor: mediaForeground,
        ),
      ],
    );
  }

  /// The translucent glass card holding the shared tabs. A shaped
  /// `Material` (not a decorated box) so the rows' ink and selected-tile
  /// colours paint on it instead of hiding underneath.
  Widget _glassTabs(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainerHigh.withValues(alpha: 0.58),
      shape: RoundedRectangleBorder(
        side: BorderSide(color: scheme.outlineVariant.withValues(alpha: 0.7)),
        borderRadius: BorderRadius.circular(14),
      ),
      clipBehavior: Clip.antiAlias,
      child: const FullPlayerTabs(),
    );
  }

  Widget _stacked(BuildContext context, AppLocalizations l10n, Track track) {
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
              padding: const EdgeInsets.fromLTRB(24, 16, 24, 8),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  FullPlayerCover(
                    coverPath: coverPath,
                    coverLetter: track.album,
                    coverSemanticLabel: track.title,
                    extent: extent,
                  ),
                  const SizedBox(width: 16),
                  Expanded(child: _titleBlock(context, l10n, track)),
                ],
              ),
            ),
            const Expanded(child: FullPlayerTabs()),
            // Below 1000 dp there is no head block to carry the transport,
            // so the shared section stays pinned at the bottom here.
            FullPlayerTransportSection(
              playback: playback,
              queue: queue,
              audio: audio,
            ),
          ],
        );
      },
    );
  }

  Widget _titleBlock(BuildContext context, AppLocalizations l10n, Track track) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final String? spec = specChipLabel(l10n, track, platform.streamInfo);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          track.title,
          maxLines: 2,
          overflow: TextOverflow.ellipsis,
          style: text.headlineSmall,
        ),
        const SizedBox(height: 4),
        Text(
          track.album.isEmpty
              ? track.artist
              : l10n.playerArtistAlbum(track.artist, track.album),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: text.bodyLarge?.copyWith(color: scheme.onSurfaceVariant),
        ),
        const SizedBox(height: 12),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: <Widget>[
            StreamSpecChip(label: spec),
            OutputChip(
              status: platform.directStatus,
              audioKind: audio.bitPerfectKind,
              streamInfo: platform.streamInfo,
              onPressed: onAudioPressed,
            ),
          ],
        ),
      ],
    );
  }
}
