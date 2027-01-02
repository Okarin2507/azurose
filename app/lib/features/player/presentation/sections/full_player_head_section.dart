/// The wide full player's head block (WP5.19b): title/artist/like, the
/// spec and output chips, and (in the one-block layout) the seek +
/// transport section under them.
///
/// Split out of `full_player_wide_layout.dart` (WP5.19b r1, §3.8
/// file-size rule). The stacked layout (840–999 dp, and the short-height
/// fallback) reuses it with [includeTransport] false — its transport
/// stays pinned at the bottom — so the title, the tertiary heart and
/// the chips share one implementation at every wide width, including
/// their colours over the blurred backdrop: white foreground text and
/// icons, except the liked heart which keeps the scheme's tertiary,
/// and the chips on their explicit surface fill ([onDarkBackdrop]).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/player/presentation/widgets/bar/expressive_icon_morph.dart';
import 'package:azurose/features/player/presentation/widgets/bar/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/bar/stream_spec_chip.dart';
import 'package:material_ui/material_ui.dart';

/// Title/artist/like + chips (+ transport when [includeTransport]).
class FullPlayerHeadSection extends StatelessWidget {
  const FullPlayerHeadSection({
    required this.track,
    required this.platform,
    required this.audio,
    required this.liked,
    required this.onLikePressed,
    required this.onAudioPressed,
    this.mediaForeground,
    this.compact = false,
    this.includeTransport = true,
    this.playback,
    this.queue,
    super.key,
  }) : assert(
         !includeTransport || (playback != null && queue != null),
         'includeTransport needs playback and queue',
       );

  final Track track;
  final PlatformState platform;
  final AudioState audio;
  final bool liked;

  /// Toggles the favourite (the wide layout owns the command call).
  final VoidCallback onLikePressed;

  /// Opens the audio panel (the output chip).
  final VoidCallback onAudioPressed;

  /// On-media foreground over the dark scrim; null on the tonal
  /// gradient fallback, where the scheme roles apply. Non-null also
  /// switches the chips to their on-dark surface fill.
  final Color? mediaForeground;

  /// Short block: the smaller title role.
  final bool compact;

  /// The one-block layout carries seek + transport here; the stacked
  /// layout pins its own transport at the bottom instead.
  final bool includeTransport;
  final PlaybackState? playback;
  final QueueState? queue;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Color variant =
        mediaForeground?.withValues(alpha: 0.78) ?? scheme.onSurfaceVariant;
    final bool onDarkBackdrop = mediaForeground != null;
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
                    style: (compact ? text.titleLarge : text.headlineMedium)
                        ?.copyWith(
                          color: mediaForeground,
                          fontWeight: FontWeight.w700,
                        ),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    track.album.isEmpty
                        ? track.artist
                        : l10n.playerArtistAlbum(track.artist, track.album),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: (compact ? text.bodyMedium : text.titleMedium)
                        ?.copyWith(color: variant),
                  ),
                ],
              ),
            ),
            if (track.isLocal)
              IconButton(
                icon: ExpressiveHeartIcon(
                  liked: liked,
                  color: liked
                      ? scheme.tertiary
                      : (mediaForeground ?? scheme.onSurfaceVariant),
                ),
                isSelected: liked,
                tooltip: liked
                    ? l10n.actionRemoveFromFavorites
                    : l10n.actionAddToFavorites,
                onPressed: onLikePressed,
              ),
          ],
        ),
        const SizedBox(height: 10),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: <Widget>[
            StreamSpecChip(label: spec, onDarkBackdrop: onDarkBackdrop),
            OutputChip(
              status: platform.directStatus,
              audioKind: audio.bitPerfectKind,
              streamInfo: platform.streamInfo,
              onPressed: onAudioPressed,
              onDarkBackdrop: onDarkBackdrop,
            ),
          ],
        ),
        if (includeTransport) ...<Widget>[
          SizedBox(height: compact ? 6 : 10),
          FullPlayerTransportSection(
            playback: playback!,
            queue: queue!,
            audio: audio,
            embedded: true,
            compact: compact,
            foregroundColor: mediaForeground,
          ),
        ],
      ],
    );
  }
}
