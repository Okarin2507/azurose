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
import 'package:azurose/features/player/presentation/widgets/bar/expressive_icon_morph.dart';
import 'package:azurose/features/player/presentation/widgets/bar/seek_bar.dart';
import 'package:azurose/features/player/presentation/widgets/bar/volume_controls.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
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
    this.showVolume = true,
    this.compact = false,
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

  /// Whether to render the inline volume row when not [embedded]. Compact
  /// mobile layouts set this false (volume & DAC controls live in the Audio
  /// panel, one tap from the top bar or output chip, matching Compose 1.0.1).
  final bool showVolume;

  /// Slightly tighter button sizes for short viewports / landscape phones.
  final bool compact;

  /// On-media foreground for the transport icons and seek labels over the
  /// blurred backdrop; null keeps the scheme roles (compact layout).
  final Color? foregroundColor;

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
              ? const EdgeInsets.only(top: 6)
              : EdgeInsets.fromLTRB(20, 4, 20, compact ? 10 : 16),
          child: LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              final ColorScheme scheme = Theme.of(context).colorScheme;
              // Compact widths cannot fit transport + volume on one row
              // (§4.7 puts the volume under the transport there).
              final bool narrow = constraints.maxWidth < 560;
              final bool tighten = compact || constraints.maxWidth < 340;
              final double modeBtnSize = tighten ? 40 : 44;
              final double skipBtnSize = tighten ? 46 : 52;
              final double playBtnSize = tighten ? 56 : 64;
              final double ctrlGap = tighten ? 8 : 12;
              final ButtonStyle modeStyle = foregroundColor != null
                  ? IconButton.styleFrom(
                      foregroundColor: foregroundColor!.withValues(alpha: 0.85),
                      disabledForegroundColor: foregroundColor!.withValues(
                        alpha: 0.38,
                      ),
                      minimumSize: Size.square(modeBtnSize),
                    )
                  : IconButton.styleFrom(minimumSize: Size.square(modeBtnSize));
              final ButtonStyle activeModeStyle = foregroundColor != null
                  ? IconButton.styleFrom(
                      backgroundColor: Colors.transparent,
                      foregroundColor: foregroundColor,
                      disabledForegroundColor: foregroundColor!.withValues(
                        alpha: 0.38,
                      ),
                      minimumSize: Size.square(modeBtnSize),
                    )
                  : IconButton.styleFrom(
                      backgroundColor: Colors.transparent,
                      foregroundColor: scheme.primary,
                      minimumSize: Size.square(modeBtnSize),
                    );
              final ButtonStyle skipStyle = foregroundColor != null
                  ? IconButton.styleFrom(
                      backgroundColor: Colors.transparent,
                      foregroundColor: foregroundColor,
                      disabledForegroundColor: foregroundColor!.withValues(
                        alpha: 0.38,
                      ),
                      minimumSize: Size.square(skipBtnSize),
                    )
                  : IconButton.styleFrom(
                      backgroundColor: Colors.transparent,
                      foregroundColor: scheme.onSurface,
                      disabledForegroundColor: scheme.onSurface.withValues(
                        alpha: 0.38,
                      ),
                      minimumSize: Size.square(skipBtnSize),
                    );
              final ButtonStyle playStyle = foregroundColor != null
                  ? IconButton.styleFrom(
                      backgroundColor: Colors.transparent,
                      foregroundColor: foregroundColor,
                      disabledForegroundColor: foregroundColor!.withValues(
                        alpha: 0.38,
                      ),
                      minimumSize: Size.square(playBtnSize),
                    )
                  : IconButton.styleFrom(
                      backgroundColor: Colors.transparent,
                      foregroundColor: scheme.onSurface,
                      disabledForegroundColor: scheme.onSurface.withValues(
                        alpha: 0.38,
                      ),
                      minimumSize: Size.square(playBtnSize),
                    );
              final List<Widget> transport = <Widget>[
                IconButton(
                  iconSize: tighten ? 20 : 22,
                  icon: const Icon(AzuroseIcons.shuffle),
                  style: queue.shuffle ? activeModeStyle : modeStyle,
                  tooltip: l10n.playerShuffle,
                  isSelected: queue.shuffle,
                  onPressed: track == null
                      ? null
                      : () => controller.toggleShuffle().ignore(),
                ),
                SizedBox(width: ctrlGap),
                IconButton(
                  iconSize: tighten ? 30 : 34,
                  icon: const Icon(AzuroseIcons.skipPrevious, fill: 1),
                  style: skipStyle,
                  tooltip: l10n.playerPreviousTooltip,
                  onPressed: track != null && queue.canPrevious
                      ? () => controller.previous().ignore()
                      : null,
                ),
                SizedBox(width: ctrlGap),
                IconButton(
                  iconSize: tighten ? 42 : 48,
                  style: playStyle,
                  icon: playback.buffering
                      ? const SizedBox.square(
                          dimension: 28,
                          child: ExcludeSemantics(
                            child: AzuroseCircularProgress(strokeWidth: 2.5),
                          ),
                        )
                      : ExpressivePlayPauseIcon(
                          playing: playing,
                          size: tighten ? 42 : 48,
                        ),
                  tooltip: playing
                      ? l10n.playerPauseTooltip
                      : l10n.playerPlayTooltip,
                  onPressed: track == null
                      ? null
                      : () => controller.togglePlayPause().ignore(),
                ),
                SizedBox(width: ctrlGap),
                IconButton(
                  iconSize: tighten ? 30 : 34,
                  icon: const Icon(AzuroseIcons.skipNext, fill: 1),
                  style: skipStyle,
                  tooltip: l10n.playerNextTooltip,
                  onPressed: track != null && queue.canNext
                      ? () => controller.next().ignore()
                      : null,
                ),
                SizedBox(width: ctrlGap),
                IconButton(
                  iconSize: tighten ? 20 : 22,
                  icon: Icon(
                    queue.repeat == RepeatMode.one
                        ? AzuroseIcons.repeatOne
                        : AzuroseIcons.repeat,
                  ),
                  style: queue.repeat != RepeatMode.off
                      ? activeModeStyle
                      : modeStyle,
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
              if (embedded || !showVolume) {
                // Centred transport row (wide head block & compact phone layout).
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
                    const SizedBox(height: 8),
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
