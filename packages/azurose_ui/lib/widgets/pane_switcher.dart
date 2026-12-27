/// Shared fade-through transition for pane switchers: the outgoing child fades
/// out over the first 35% of the exit before the incoming child fades in over
/// the remaining 65%, with a subtle vertical slide. Snaps immediately when
/// `MediaQuery.disableAnimations` is enabled.
library;

import 'package:material_ui/material_ui.dart';

/// Animated content swap for detail/tab panes using a non-overlapping
/// fade-through curve.
class PaneSwitcher extends StatelessWidget {
  const PaneSwitcher({
    required this.child,
    this.expand = true,
    super.key,
  });

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  /// Fill the parent's bounded constraints (`StackFit.expand`) when true.
  final bool expand;

  @override
  Widget build(BuildContext context) {
    if (MediaQuery.disableAnimationsOf(context)) {
      return child;
    }
    return AnimatedSwitcher(
      duration: Durations.short4,
      reverseDuration: Durations.short4,
      switchInCurve: const Interval(0.35, 1.0, curve: Curves.easeOutCubic),
      // AnimatedSwitcher drives the outgoing controller from 1.0 -> 0.0 and
      // evaluates `reverseCurve.transform(t)` directly, so [0.65, 1.0] clears
      // the outgoing pane during the first 35% of the exit (before switchIn
      // starts at 0.35).
      switchOutCurve: const Interval(0.65, 1.0, curve: Curves.easeOut),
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
                final double dy = outgoing ? 0 : 0.015 * (1 - animation.value);
                return FractionalTranslation(
                  translation: Offset(0, dy),
                  child: child,
                );
              },
            ),
          ),
      child: child,
    );
  }
}
