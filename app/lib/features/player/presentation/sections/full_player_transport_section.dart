/// Seek + transport + volume of the full player (WP5.3, UX_SPEC §4.7).
///
/// Shuffle, previous, play/pause, next and repeat, the seek line (the
/// shared `SeekBar`, so ticks rebuild only the seek row — §7.3 rule 4),
/// the volume controls and, on wide windows, the labelled "Audio" tonal
/// button that opens Settings → Audio output (the O4 panel replaces that
/// destination wiring in WP5.6). Like and add-to-playlist are GAP-B1/WP5.6
/// (no bridge wrapper yet — the player bar omits them the same way).
/// States follow §8.1 S11: buffering shows a spinner on the play button;
/// a playback failure shows the error surface with Skip only while the
/// track recorded with the notice is still current (the projection store
/// owns that key and the dismissal — WP5.3 review round 1).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose/features/player/presentation/widgets/volume_controls.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The seek line, transport row and volume of the full player.
class FullPlayerTransportSection extends ConsumerWidget {
  const FullPlayerTransportSection({
    required this.playback,
    required this.queue,
    required this.audio,
    this.showAudioButton = false,
    this.onAudioPressed,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;

  /// Wide layer only: the labelled Audio button beside the volume (§4.7).
  final bool showAudioButton;
  final VoidCallback? onAudioPressed;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final Track? track = playback.current;
    final bool playing = playback.playing;
    final ({Notice? notice, String? failedKey, bool dismissed}) failure = ref
        .watch(
          projectionProvider.select(
            (ProjectionState s) => (
              notice: s.notice,
              failedKey: s.playbackFailedTrackKey,
              dismissed: s.playbackFailedDismissed,
            ),
          ),
        );
    // The banner lives only as long as the failed track itself: once the
    // engine auto-advances (or the user skips), it must not cover — or
    // skip — the healthy next track.
    final bool showFailure =
        failure.notice?.code == NoticeCode.playbackFailed &&
        track != null &&
        failure.failedKey == track.key &&
        !failure.dismissed;

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (showFailure)
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
            child: _PlaybackFailedBanner(
              onSkip: () {
                ref.read(projectionProvider.notifier).dismissPlaybackFailure();
                controller.next().ignore();
              },
            ),
          ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          child: SeekBar(
            controller: controller,
            trackKey: track?.key ?? '',
            durationS: playback.durationS,
            semanticLabel: l10n.playerSeek,
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 4, 24, 16),
          child: LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              // Compact widths cannot fit transport + volume on one row
              // (§4.7 puts the volume under the transport there).
              final bool narrow = constraints.maxWidth < 560;
              final List<Widget> transport = <Widget>[
                IconButton(
                  icon: const Icon(AzuroseIcons.shuffle),
                  tooltip: l10n.playerShuffle,
                  isSelected: queue.shuffle,
                  onPressed: track == null
                      ? null
                      : () => controller.toggleShuffle().ignore(),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.skipPrevious),
                  tooltip: l10n.playerPreviousTooltip,
                  onPressed: track != null && queue.canPrevious
                      ? () => controller.previous().ignore()
                      : null,
                ),
                IconButton.filled(
                  icon: playback.buffering
                      ? const SizedBox.square(
                          dimension: 24,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : Icon(
                          playing ? AzuroseIcons.pause : AzuroseIcons.playArrow,
                        ),
                  tooltip: playing
                      ? l10n.playerPauseTooltip
                      : l10n.playerPlayTooltip,
                  onPressed: track == null
                      ? null
                      : () => controller.togglePlayPause().ignore(),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.skipNext),
                  tooltip: l10n.playerNextTooltip,
                  onPressed: track != null && queue.canNext
                      ? () => controller.next().ignore()
                      : null,
                ),
                IconButton(
                  icon: Icon(
                    queue.repeat == RepeatMode.one
                        ? AzuroseIcons.repeatOne
                        : AzuroseIcons.repeat,
                  ),
                  tooltip: l10n.playerRepeat,
                  isSelected: queue.repeat != RepeatMode.off,
                  onPressed: track == null
                      ? null
                      : () => controller.cycleRepeat().ignore(),
                ),
              ];
              final List<Widget> trailing = <Widget>[
                VolumeControls(
                  volume: audio.volume,
                  muted: audio.muted,
                  onMutePressed: () => controller.toggleMute().ignore(),
                  onVolumeChanged: (double v) =>
                      controller.setVolume(v).ignore(),
                ),
                if (showAudioButton) ...<Widget>[
                  const SizedBox(width: 8),
                  FilledButton.tonal(
                    onPressed: onAudioPressed,
                    child: Text(l10n.playerAudio),
                  ),
                ],
              ];
              if (narrow) {
                return Column(
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    Row(mainAxisSize: MainAxisSize.min, children: transport),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.end,
                      children: trailing,
                    ),
                  ],
                );
              }
              return Row(
                children: <Widget>[...transport, const Spacer(), ...trailing],
              );
            },
          ),
        ),
      ],
    );
  }
}

/// "Can't play this file" + Skip (§8.1 S11), in the §8.2 state parts.
class _PlaybackFailedBanner extends StatelessWidget {
  const _PlaybackFailedBanner({required this.onSkip});

  final VoidCallback onSkip;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    return Material(
      color: theme.colorScheme.errorContainer,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        child: Row(
          children: <Widget>[
            Icon(
              AzuroseIcons.musicNote,
              color: theme.colorScheme.onErrorContainer,
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                l10n.playerPlaybackFailed,
                style: theme.textTheme.bodyMedium?.copyWith(
                  color: theme.colorScheme.onErrorContainer,
                ),
              ),
            ),
            FilledButton(onPressed: onSkip, child: Text(l10n.playerSkipTrack)),
          ],
        ),
      ),
    );
  }
}
