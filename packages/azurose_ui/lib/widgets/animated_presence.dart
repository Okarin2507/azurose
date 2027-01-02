/// Spring-driven 0..1 presence transition built on [AzuroseMotion].
///
/// Unmounts [child] once fully closed (zero tickers/focus/semantics when
/// hidden), snaps instantaneously when `MediaQuery.disableAnimations` is active
/// or when [snapClosed] is set, and shares the official Material 3 Expressive
/// spring physics across shell panes, floating banners, and hover controls.
library;

import 'package:azurose_ui/theme/motion.dart';
import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

/// Animates [child] into and out of the tree using [AzuroseMotion]'s springs.
class AzuroseAnimatedPresence extends StatefulWidget {
  const AzuroseAnimatedPresence({
    required this.visible,
    required this.builder,
    required this.child,
    this.snapClosed = false,
    this.fast = false,
    this.animateInitial = false,
    super.key,
  });

  final bool visible;

  /// When true and [visible] is false, unmounts immediately without a closing
  /// spring (e.g. inline SupportingPane handing off to overlay SupportingPane).
  final bool snapClosed;

  /// Uses [AzuroseMotion.spatialFast] instead of [AzuroseMotion.spatialDefault]
  /// for small controls such as card hover buttons and corner notices.
  final bool fast;

  /// When true and initially [visible], plays the enter spring from 0 to 1 on
  /// first mount (used by newly mounted floating corner notices).
  final bool animateInitial;

  final Widget Function(BuildContext context, double t, Widget child) builder;
  final Widget child;

  @override
  State<AzuroseAnimatedPresence> createState() =>
      _AzuroseAnimatedPresenceState();
}

class _AzuroseAnimatedPresenceState extends State<AzuroseAnimatedPresence>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController.unbounded(
    vsync: this,
  );
  bool _disabled = false;
  bool _target = false;
  bool _ready = false;
  int _gen = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final bool disabled =
        MediaQuery.disableAnimationsOf(context) ||
        !TickerMode.valuesOf(context).enabled;
    if (disabled && !_disabled) {
      _gen++;
      _controller.stop();
    }
    _disabled = disabled;
    _sync();
  }

  @override
  void didUpdateWidget(covariant AzuroseAnimatedPresence oldWidget) {
    super.didUpdateWidget(oldWidget);
    _sync();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _sync() {
    final double target = widget.visible ? 1 : 0;
    if (!_ready) {
      _ready = true;
      _target = widget.visible;
      if (widget.visible && widget.animateInitial && !_disabled) {
        _controller.value = 0;
        _animateTo(1);
      } else {
        _controller.value = target;
      }
      return;
    }
    if (_disabled || (widget.snapClosed && !widget.visible)) {
      _gen++;
      _controller.stop();
      _target = widget.visible;
      _controller.value = target;
      return;
    }
    if (_target == widget.visible) {
      return;
    }
    _target = widget.visible;
    _animateTo(target);
  }

  void _animateTo(double target) {
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    final SpringDescription spring = widget.fast
        ? motion.spatialFast
        : motion.spatialDefault;
    final double start = _controller.value.clamp(0.0, 1.0).toDouble();
    final double velocity = _controller.isAnimating ? _controller.velocity : 0;
    final int gen = ++_gen;
    _controller.stop();
    _controller.value = start;
    _controller
        .animateWith(SpringSimulation(spring, start, target, velocity))
        .whenCompleteOrCancel(() {
          if (mounted && gen == _gen) {
            _controller.value = target;
          }
        });
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      child: widget.child,
      builder: (BuildContext context, Widget? child) {
        if (!widget.visible &&
            (_disabled ||
                (!_controller.isAnimating && _controller.value <= 0.001))) {
          return const SizedBox.shrink();
        }
        final double t = _controller.value.clamp(0.0, 1.0).toDouble();
        final Widget gated = widget.visible
            ? child!
            : IgnorePointer(
                child: ExcludeFocus(child: ExcludeSemantics(child: child!)),
              );
        return widget.builder(context, t, gated);
      },
    );
  }
}
