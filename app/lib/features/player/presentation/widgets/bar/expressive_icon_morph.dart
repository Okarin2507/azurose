/// Shared Material 3 Expressive micro-animations for playback controls:
/// smooth play/pause icon morph and bouncy heart toggle. Honors
/// `MediaQuery.disableAnimations` everywhere.
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Morphs between Play and Pause with a crisp fade + subtle scale/rotate.
class ExpressivePlayPauseIcon extends StatelessWidget {
  const ExpressivePlayPauseIcon({
    required this.playing,
    this.fill = 1,
    this.size,
    this.color,
    super.key,
  });

  final bool playing;
  final double fill;
  final double? size;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final double resolvedSize = size ?? IconTheme.of(context).size ?? 24;
    final Widget glyph = Icon(
      playing ? AzuroseIcons.pause : AzuroseIcons.playArrow,
      fill: fill,
      size: size,
      color: color,
    );
    // Optical centering: the play triangle leans slightly left without a badge.
    final Widget icon = playing
        ? KeyedSubtree(key: const ValueKey<bool>(true), child: glyph)
        : KeyedSubtree(
            key: const ValueKey<bool>(false),
            child: Transform.translate(
              offset: Offset(resolvedSize * 0.03, 0),
              child: glyph,
            ),
          );
    if (MediaQuery.disableAnimationsOf(context)) {
      return icon;
    }
    return AnimatedSwitcher(
      duration: Durations.short4,
      switchInCurve: Curves.easeOutBack,
      switchOutCurve: Curves.easeIn,
      transitionBuilder: (Widget child, Animation<double> animation) =>
          FadeTransition(
            opacity: animation,
            child: ScaleTransition(
              scale: Tween<double>(begin: 0.72, end: 1).animate(animation),
              child: child,
            ),
          ),
      child: icon,
    );
  }
}

/// Favourite heart with a subtle spring scale pop whenever [liked] changes.
class ExpressiveHeartIcon extends StatefulWidget {
  const ExpressiveHeartIcon({
    required this.liked,
    required this.color,
    this.size,
    super.key,
  });

  final bool liked;
  final Color color;
  final double? size;

  @override
  State<ExpressiveHeartIcon> createState() => _ExpressiveHeartIconState();
}

class _ExpressiveHeartIconState extends State<ExpressiveHeartIcon>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 280),
  );
  late final Animation<double> _scale = TweenSequence<double>(
    <TweenSequenceItem<double>>[
      TweenSequenceItem<double>(
        tween: Tween<double>(
          begin: 1,
          end: 1.28,
        ).chain(CurveTween(curve: Curves.easeOutCubic)),
        weight: 45,
      ),
      TweenSequenceItem<double>(
        tween: Tween<double>(
          begin: 1.28,
          end: 1,
        ).chain(CurveTween(curve: Curves.easeOutBack)),
        weight: 55,
      ),
    ],
  ).animate(_controller);

  @override
  void didUpdateWidget(covariant ExpressiveHeartIcon oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.liked != widget.liked &&
        !MediaQuery.disableAnimationsOf(context)) {
      _controller.forward(from: 0);
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ScaleTransition(
      scale: _scale,
      child: Icon(
        AzuroseIcons.favorite,
        fill: widget.liked ? 1 : 0,
        color: widget.color,
        size: widget.size,
      ),
    );
  }
}
