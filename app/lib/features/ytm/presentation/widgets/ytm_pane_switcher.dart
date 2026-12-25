// Crisp fade-through transition when the YouTube Music view changes between
// search and the Home / Explore / Library sections; snaps instantly when
// `MediaQuery.disableAnimations` is set.
library;

import 'package:material_ui/material_ui.dart';

/// Animated content swap for the YTM destination body.
class YtmPaneSwitcher extends StatelessWidget {
  const YtmPaneSwitcher({required this.child, super.key});

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (MediaQuery.disableAnimationsOf(context)) {
      return child;
    }
    return AnimatedSwitcher(
      duration: Durations.short4,
      reverseDuration: Durations.short4,
      switchInCurve: const Interval(0.35, 1.0, curve: Curves.easeOutCubic),
      switchOutCurve: const Interval(0.0, 0.35, curve: Curves.easeIn),
      layoutBuilder: (Widget? currentChild, List<Widget> previousChildren) =>
          Stack(
            alignment: Alignment.topCenter,
            fit: StackFit.expand,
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
