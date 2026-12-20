// Fade + subtle vertical slide when the YouTube Music view changes between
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
      duration: Durations.medium1,
      switchInCurve: Easing.emphasizedDecelerate,
      switchOutCurve: Easing.standard,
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
      transitionBuilder: (Widget child, Animation<double> animation) {
        final Animation<Offset> slide = Tween<Offset>(
          begin: const Offset(0, 0.015),
          end: Offset.zero,
        ).animate(animation);
        return FadeTransition(
          opacity: animation,
          child: SlideTransition(position: slide, child: child),
        );
      },
      child: child,
    );
  }
}
