/// Shared expressive fade-through / shared-axis transition for pane and tab
/// switchers: the outgoing child clears before the incoming child arrives
/// (zero ghosting), using `AzuroseMotion.emphasizedDecelerate`. When
/// [direction] is non-zero (+1 forward, -1 backward), children glide along the
/// horizontal axis like Material 3 Shared Axis X; otherwise a subtle vertical
/// fade-through is used. Snaps immediately when `MediaQuery.disableAnimations`
/// is enabled.
library;

import 'package:azurose_ui/theme/motion.dart';
import 'package:material_ui/material_ui.dart';

/// Animated content swap for detail/tab panes using a non-overlapping
/// expressive fade-through or directional horizontal slide.
class PaneSwitcher extends StatelessWidget {
  const PaneSwitcher({
    required this.child,
    this.expand = true,
    this.direction = 0,
    super.key,
  });

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  /// Fill the parent's bounded constraints (`StackFit.expand`) when true.
  final bool expand;

  /// Slide axis hint for horizontal tab switches: `+1` slides incoming content
  /// in from the right, `-1` from the left, `0` uses a subtle vertical rise.
  final int direction;

  static const Duration _duration = Duration(milliseconds: 260);

  @override
  Widget build(BuildContext context) {
    if (MediaQuery.disableAnimationsOf(context)) {
      return child;
    }
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    final int slideDir = direction.sign;
    return AnimatedSwitcher(
      duration: _duration,
      reverseDuration: _duration,
      switchInCurve: Interval(
        0.28,
        1.0,
        curve: motion.emphasizedDecelerate,
      ),
      // AnimatedSwitcher drives the outgoing controller from 1.0 -> 0.0 and
      // evaluates `reverseCurve.transform(t)` directly, so [0.72, 1.0] clears
      // the outgoing pane during the first 28% of the exit (before switchIn
      // starts at 0.28).
      switchOutCurve: Interval(
        0.72,
        1.0,
        curve: motion.emphasizedAccelerate,
      ),
      layoutBuilder: (Widget? currentChild, List<Widget> previousChildren) =>
          Stack(
            alignment: Alignment.topCenter,
            fit: expand ? StackFit.expand : StackFit.loose,
            children: <Widget>[
              for (final Widget p in previousChildren)
                IgnorePointer(
                  child: ExcludeFocus(
                    child: TickerMode(enabled: false, child: p),
                  ),
                ),
              ?currentChild,
            ],
          ),
      transitionBuilder: (Widget pane, Animation<double> animation) =>
          FadeTransition(
            opacity: animation,
            child: AnimatedBuilder(
              animation: animation,
              child: pane,
              builder: (BuildContext context, Widget? child) {
                final bool outgoing =
                    animation.status == AnimationStatus.reverse ||
                    animation.status == AnimationStatus.dismissed;
                final double remain = 1 - animation.value;
                final Offset translation = slideDir != 0
                    ? Offset(
                        outgoing
                            ? -slideDir * 0.025 * remain
                            : slideDir * 0.045 * remain,
                        0,
                      )
                    : Offset(0, outgoing ? 0 : 0.015 * remain);
                final double scale = outgoing
                    ? 1.0
                    : 0.988 + 0.012 * animation.value;
                return FractionalTranslation(
                  translation: translation,
                  child: Transform.scale(scale: scale, child: child),
                );
              },
            ),
          ),
      child: child,
    );
  }
}
