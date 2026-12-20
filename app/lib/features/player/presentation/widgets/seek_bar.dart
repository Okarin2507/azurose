/// The seek slider of the persistent player bar (UX_SPEC §2.4).
///
/// Feature-private: the player bar imports it directly; it is not part of the player barrel.
library;

import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The seek slider and its elapsed / remaining labels, driven by the position
/// notifier so ticks never rebuild the bar (§7.3 rule 4).
///
/// While the user drags, ticks are ignored and the thumb follows the pointer:
/// the engine emits a tick up to four times a second, and letting it overwrite
/// the drag made the thumb jump back (I7). `onChangeEnd` seeks once and hands
/// the value back to the notifier.
///
/// The timestamps use tabular figures beside the zero-padding Slider track
/// (WP-DESK-1), so the row stays aligned without fixed-width boxes that wrap
/// at large text scales. On narrow rows the remaining label drops first.
class SeekBar extends ConsumerStatefulWidget {
  const SeekBar({
    required this.controller,
    required this.trackKey,
    required this.durationS,
    required this.semanticLabel,
    this.labelColor,
    this.compact = false,
    super.key,
  });

  final PlayerController controller;

  /// The current track's opaque key; a change drops a drag left over from the previous track.
  final String trackKey;
  final double durationS;
  final String semanticLabel;

  /// Colour for the elapsed/remaining labels; null keeps the theme role.
  final Color? labelColor;

  /// Desktop-compact slim seek bar (26 dp, zero-padding slider track). Mobile
  /// keeps the default 48 dp touch target (§3.6).
  final bool compact;

  @override
  ConsumerState<SeekBar> createState() => _SeekBarState();
}

class _SeekBarState extends ConsumerState<SeekBar> {
  /// The value under the pointer while a drag is in progress; null otherwise.
  double? _dragValue;

  @override
  void didUpdateWidget(covariant SeekBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    // The widget stays mounted across a track change so the slider keeps focus; only the drag
    // state resets. A duration change on the same track must drop the old drag too, or the thumb
    // would point past the new end.
    if (oldWidget.trackKey != widget.trackKey ||
        oldWidget.durationS != widget.durationS) {
      _dragValue = null;
    }
  }

  /// Below this row width both time labels and the slider no longer fit; the
  /// remaining label goes first, so a tight player bar never overflows.
  static const double _bothLabelsMinWidth = 128;

  @override
  Widget build(BuildContext context) {
    final ValueNotifier<double> position = ref.watch(playbackPositionProvider);
    final TextTheme text = Theme.of(context).textTheme;
    final double duration = widget.durationS;
    final double max = duration > 0 ? duration : 1;
    // §7.3 rule 4: the boundary keeps each tick's repaint inside the seek row
    // instead of dirtying the player bar.
    return RepaintBoundary(
      child: ValueListenableBuilder<double>(
        valueListenable: position,
        builder: (BuildContext context, double value, Widget? _) {
          final double shown = clampDouble(_dragValue ?? value, 0, max);
          return LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              final double labelScale = MediaQuery.textScalerOf(
                context,
              ).scale(1);
              final bool showRemaining =
                  constraints.maxWidth >= _bothLabelsMinWidth * labelScale;
              final TextStyle? labelStyle = text.labelSmall?.copyWith(
                color: widget.labelColor,
                fontFeatures: const <FontFeature>[
                  FontFeature.tabularFigures(),
                ],
              );
              final Widget slider = Slider(
                value: shown,
                max: max,
                semanticFormatterCallback: (double v) =>
                    '${widget.semanticLabel} ${formatDuration(v)}',
                onChangeStart: duration <= 0
                    ? null
                    : (double v) => setState(
                        () => _dragValue = clampDouble(v, 0, max),
                      ),
                onChanged: duration <= 0
                    ? null
                    : (double v) => setState(
                        () => _dragValue = clampDouble(v, 0, max),
                      ),
                onChangeEnd: duration <= 0
                    ? null
                    : (double v) {
                        setState(() => _dragValue = null);
                        widget.controller.seek(clampDouble(v, 0, duration));
                      },
              );
              final Widget trackControl = widget.compact
                  ? SizedBox(
                      height: 26,
                      child: SliderTheme(
                        data: Theme.of(context).sliderTheme.copyWith(
                          padding: EdgeInsets.zero,
                          thumbShape: const RoundSliderThumbShape(
                            enabledThumbRadius: 6,
                            disabledThumbRadius: 6,
                            elevation: 0,
                            pressedElevation: 0,
                          ),
                          overlayShape: const RoundSliderOverlayShape(
                            overlayRadius: 12,
                          ),
                        ),
                        child: slider,
                      ),
                    )
                  : slider;
              return ConstrainedBox(
                constraints: BoxConstraints(
                  minHeight: widget.compact ? 26 : 48,
                ),
                child: Row(
                  children: <Widget>[
                    Text(
                      formatDuration(shown),
                      maxLines: 1,
                      softWrap: false,
                      style: labelStyle,
                    ),
                    const SizedBox(width: 8),
                    Expanded(child: trackControl),
                    if (showRemaining) ...<Widget>[
                      const SizedBox(width: 8),
                      Text(
                        '-${formatDuration(clampDouble(duration - shown, 0, duration))}',
                        maxLines: 1,
                        softWrap: false,
                        style: labelStyle,
                      ),
                    ],
                  ],
                ),
              );
            },
          );
        },
      ),
    );
  }
}
