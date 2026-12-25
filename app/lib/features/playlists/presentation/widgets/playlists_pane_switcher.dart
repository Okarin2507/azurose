// Crisp fade-through transition for desktop Playlists pane changes; snaps
// instantly when `MediaQuery.disableAnimations` is set.
library;

import 'package:material_ui/material_ui.dart';

/// Animated content swap for the wide Playlists detail pane.
class PlaylistsPaneSwitcher extends StatelessWidget {
  const PlaylistsPaneSwitcher({
    required this.child,
    this.expand = true,
    super.key,
  });

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  /// Fill the parent's bounded constraints (true inside the wide detail pane).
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
      switchOutCurve: const Interval(0.0, 0.35, curve: Curves.easeIn),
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
