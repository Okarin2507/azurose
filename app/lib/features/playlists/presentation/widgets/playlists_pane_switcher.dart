// Fade + subtle vertical slide for desktop pane changes; snaps instantly when
// `MediaQuery.disableAnimations` is set (the app's EnableAnimations setting and
// power tier fold into that flag).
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
      duration: Durations.medium1,
      switchInCurve: Easing.emphasizedDecelerate,
      switchOutCurve: Easing.standard,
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
