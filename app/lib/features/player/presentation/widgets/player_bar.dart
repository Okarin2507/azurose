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
    // UX_SPEC §4.1: the mini player hides when nothing is loaded; the desktop bar has nothing to
    // show either, and an empty 88 dp strip would only push the page up.
    if (track == null) {
      return const SizedBox.shrink();
    }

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
                key: ValueKey<String>(track?.key ?? ''),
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
///
/// While the user drags, ticks are ignored and the thumb follows the pointer: the engine emits a
/// tick up to four times a second, and letting it overwrite the drag made the thumb jump back
/// (I7). `onChangeEnd` seeks once and hands the value back to the notifier.
class _SeekBar extends ConsumerStatefulWidget {
  const _SeekBar({
    required this.controller,
    required this.durationS,
    required this.semanticLabel,
    super.key,
  });

  final PlayerController controller;
  final double durationS;
  final String semanticLabel;

  @override
  ConsumerState<_SeekBar> createState() => _SeekBarState();
}

class _SeekBarState extends ConsumerState<_SeekBar> {
  /// The value under the pointer while a drag is in progress; null otherwise.
  double? _dragValue;

  @override
  void didUpdateWidget(covariant _SeekBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    // A new track is a new widget key and resets the state; a duration change on the same state
    // must drop the old drag too, or the thumb would point past the new end.
    if (oldWidget.durationS != widget.durationS) {
      _dragValue = null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final ValueNotifier<double> position = ref.watch(playbackPositionProvider);
    final TextTheme text = Theme.of(context).textTheme;
    final double duration = widget.durationS;
    final double max = duration > 0 ? duration : 1;
    return ValueListenableBuilder<double>(
      valueListenable: position,
      builder: (BuildContext context, double value, Widget? _) {
        final double shown = clampDouble(_dragValue ?? value, 0, max);
        return Row(
          children: <Widget>[
            Text(formatDuration(shown), style: text.labelSmall),
            Expanded(
              child: Slider(
                value: shown,
                max: max,
                semanticFormatterCallback: (double v) =>
                    '${widget.semanticLabel} ${formatDuration(v)}',
                onChangeStart: duration <= 0
                    ? null
                    : (double v) =>
                          setState(() => _dragValue = clampDouble(v, 0, max)),
                onChanged: duration <= 0
                    ? null
                    : (double v) =>
                          setState(() => _dragValue = clampDouble(v, 0, max)),
                onChangeEnd: duration <= 0
                    ? null
                    : (double v) {
                        setState(() => _dragValue = null);
                        widget.controller.seek(clampDouble(v, 0, duration));
                      },
              ),
            ),
            Text(
              '-${formatDuration(clampDouble(duration - shown, 0, duration))}',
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
