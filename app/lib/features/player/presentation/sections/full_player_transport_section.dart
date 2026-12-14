/// Seek + transport + volume of the full player (WP5.3, UX_SPEC §4.7).
///
/// Shuffle, previous, play/pause, next and repeat, the seek line (the
/// shared `SeekBar`, so ticks rebuild only the seek row — §7.3 rule 4),
/// and the volume controls. WP5.19b: in its embedded form (the wide
/// layer's head block) the section drops the volume/audio trailing row
/// and its page padding, centres the transport, and takes the on-media
/// foreground colour over the blurred backdrop; the separate detached
/// bottom section of the old wide layout is gone.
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
    this.embedded = false,
    this.foregroundColor,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;

  /// Wide layer only: the labelled Audio button beside the volume (§4.7).
  final bool showAudioButton;
  final VoidCallback? onAudioPressed;

  /// The wide layer's head block (WP5.19b): no page padding, centred
  /// transport, no trailing volume/audio row (those live in the layer
  /// header and the audio panel).
  final bool embedded;

  /// On-media foreground for the transport icons and seek labels over the
  /// blurred backdrop; null keeps the scheme roles (compact layout).
  ///
  /// Applied through `IconButton.styleFrom` below, never as an
  /// `Icon(color:)`: a baked icon colour would also override the
  /// `isSelected` highlight (shuffle / repeat active) and the disabled
  /// `onPressed: null` fading (0.38 alpha) that the button style owns —
  /// over the dark scrim in a light scheme both must keep working.
  final Color? foregroundColor;

  /// The transport buttons' style for [foregroundColor], or null for the
  /// scheme defaults. Disabled keeps the conventional 0.38 alpha of the
  /// on-media colour; the selected-state background still comes from the
  /// toggleable defaults merged under this style.
  ButtonStyle? get _iconStyle => foregroundColor == null
      ? null
      : IconButton.styleFrom(
          foregroundColor: foregroundColor,
          disabledForegroundColor: foregroundColor!.withValues(alpha: 0.38),
        );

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
            padding: EdgeInsets.fromLTRB(
              embedded ? 0 : 24,
              0,
              embedded ? 0 : 24,
              8,
            ),
            child: _PlaybackFailedBanner(
              onSkip: () {
                ref.read(projectionProvider.notifier).dismissPlaybackFailure();
                controller.next().ignore();
              },
            ),
          ),
        Padding(
          padding: EdgeInsets.symmetric(horizontal: embedded ? 0 : 24),
          child: SeekBar(
            controller: controller,
            trackKey: track?.key ?? '',
            durationS: playback.durationS,
            semanticLabel: l10n.playerSeek,
            labelColor: foregroundColor,
          ),
        ),
        Padding(
          padding: embedded
              ? const EdgeInsets.only(top: 4)
              : const EdgeInsets.fromLTRB(24, 4, 24, 16),
          child: LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              // Compact widths cannot fit transport + volume on one row
              // (§4.7 puts the volume under the transport there).
              final bool narrow = constraints.maxWidth < 560;
              final List<Widget> transport = <Widget>[
                IconButton(
                  icon: const Icon(AzuroseIcons.shuffle),
                  style: _iconStyle,
                  tooltip: l10n.playerShuffle,
                  isSelected: queue.shuffle,
                  onPressed: track == null
                      ? null
                      : () => controller.toggleShuffle().ignore(),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.skipPrevious, fill: 1),
                  style: _iconStyle,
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
                          fill: 1,
                        ),
                  tooltip: playing
                      ? l10n.playerPauseTooltip
                      : l10n.playerPlayTooltip,
                  onPressed: track == null
                      ? null
                      : () => controller.togglePlayPause().ignore(),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.skipNext, fill: 1),
                  style: _iconStyle,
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
                  style: _iconStyle,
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
                  foregroundColor: foregroundColor,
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
              if (embedded) {
                // The head block's centred transport row (WP5.19b); the
                // volume and audio controls live in the layer header.
                return Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: transport,
                );
              }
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
