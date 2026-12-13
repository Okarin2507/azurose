/// The persistent player bar (UX_SPEC §2.4).
///
/// One widget for every width: the shell stacks it under the page content, and the bar itself
/// picks the compact mini layout (< 600 dp) or the desktop bar. It is dumb: it reads the
/// projection store, calls [PlayerController], and never touches the bridge (§3.8 Dart rule 2).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The player bar, or the compact mini player.
class PlayerBar extends ConsumerWidget {
  const PlayerBar({super.key});

  /// UX_SPEC §2.4: 88 dp on desktop, 64 dp for the compact mini player.
  static const double barHeight = 88;
  static const double miniHeight = 64;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlaybackState? playback = ref.watch(
      projectionProvider.select((ProjectionState s) => s.snapshot?.playback),
    );
    final Track? track = playback?.current;

    return Material(
      color: Theme.of(context).colorScheme.surfaceContainer,
      child: SafeArea(
        top: false,
        child: LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            if (constraints.maxWidth < 600) {
              return _MiniPlayer(l10n: l10n, track: track, playback: playback);
            }
            return _DesktopPlayerBar(
              l10n: l10n,
              track: track,
              playback: playback,
            );
          },
        ),
      ),
    );
  }
}

class _MiniPlayer extends ConsumerWidget {
  const _MiniPlayer({
    required this.l10n,
    required this.track,
    required this.playback,
  });

  final AppLocalizations l10n;
  final Track? track;
  final PlaybackState? playback;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final bool playing = playback?.playing ?? false;
    final double duration = playback?.durationS ?? 0;
    return SizedBox(
      height: PlayerBar.miniHeight,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          _ProgressLine(durationS: duration),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              child: Row(
                children: <Widget>[
                  Expanded(
                    child: _TrackTitle(l10n: l10n, track: track),
                  ),
                  IconButton(
                    icon: Icon(
                      playing ? AzuroseIcons.pause : AzuroseIcons.playArrow,
                    ),
                    tooltip: playing
                        ? l10n.playerPauseTooltip
                        : l10n.playerPlayTooltip,
                    onPressed: () => _run(
                      ref.read(playerControllerProvider).togglePlayPause(),
                    ),
                  ),
                  IconButton(
                    icon: const Icon(AzuroseIcons.skipNext),
                    tooltip: l10n.playerNextTooltip,
                    onPressed: () =>
                        _run(ref.read(playerControllerProvider).next()),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _DesktopPlayerBar extends ConsumerWidget {
  const _DesktopPlayerBar({
    required this.l10n,
    required this.track,
    required this.playback,
  });

  final AppLocalizations l10n;
  final Track? track;
  final PlaybackState? playback;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool playing = playback?.playing ?? false;
    final double duration = playback?.durationS ?? 0;

    return SizedBox(
      height: PlayerBar.barHeight,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Row(
          children: <Widget>[
            Expanded(
              flex: 3,
              child: _TrackTitle(l10n: l10n, track: track),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipPrevious),
              tooltip: l10n.playerPreviousTooltip,
              onPressed: () => _run(controller.previous()),
            ),
            IconButton.filled(
              icon: Icon(playing ? AzuroseIcons.pause : AzuroseIcons.playArrow),
              tooltip: playing
                  ? l10n.playerPauseTooltip
                  : l10n.playerPlayTooltip,
              onPressed: () => _run(controller.togglePlayPause()),
            ),
            IconButton(
              icon: const Icon(AzuroseIcons.skipNext),
              tooltip: l10n.playerNextTooltip,
              onPressed: () => _run(controller.next()),
            ),
            const SizedBox(width: 16),
            Expanded(
              flex: 5,
              child: _SeekBar(
                controller: controller,
                durationS: duration,
                semanticLabel: l10n.playerSeek,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _TrackTitle extends StatelessWidget {
  const _TrackTitle({required this.l10n, required this.track});

  final AppLocalizations l10n;
  final Track? track;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Track? current = track;
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          current?.title ?? l10n.playerNothingPlaying,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: text.titleSmall,
        ),
        if (current != null)
          Text(
            current.artist,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
          ),
      ],
    );
  }
}

/// The seek slider and its elapsed / remaining labels, driven by the position notifier so ticks
/// never rebuild the bar (§7.3 rule 4).
class _SeekBar extends ConsumerWidget {
  const _SeekBar({
    required this.controller,
    required this.durationS,
    required this.semanticLabel,
  });

  final PlayerController controller;
  final double durationS;
  final String semanticLabel;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ValueNotifier<double> position = ref.watch(playbackPositionProvider);
    final TextTheme text = Theme.of(context).textTheme;
    return ValueListenableBuilder<double>(
      valueListenable: position,
      builder: (BuildContext context, double value, Widget? _) {
        final double max = durationS > 0 ? durationS : 1;
        final double clamped = clampDouble(value, 0, max);
        return Row(
          children: <Widget>[
            Text(formatDuration(value), style: text.labelSmall),
            Expanded(
              child: Slider(
                value: clamped,
                max: max,
                semanticFormatterCallback: (double v) =>
                    '$semanticLabel ${formatDuration(v)}',
                onChanged: durationS <= 0
                    ? null
                    : (double v) => position.value = v,
                onChangeEnd: durationS <= 0 ? null : controller.seek,
              ),
            ),
            Text(
              '-${formatDuration((durationS - clamped).clamp(0, durationS))}',
              style: text.labelSmall,
            ),
          ],
        );
      },
    );
  }
}

/// The thin progress line along the mini player's top edge (UX_SPEC §2.4).
class _ProgressLine extends ConsumerWidget {
  const _ProgressLine({required this.durationS});

  final double durationS;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ValueNotifier<double> position = ref.watch(playbackPositionProvider);
    return ValueListenableBuilder<double>(
      valueListenable: position,
      builder: (BuildContext context, double value, Widget? _) =>
          LinearProgressIndicator(
            // Determinate even when nothing plays: an indeterminate bar would animate forever.
            value: durationS <= 0 ? 0 : clampDouble(value / durationS, 0, 1),
            minHeight: 2,
          ),
    );
  }
}

void _run(Future<void> action) {
  // The controller already catches and logs bridge failures.
  action.ignore();
}
