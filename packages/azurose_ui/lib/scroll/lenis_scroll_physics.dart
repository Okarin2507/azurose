/// Lenis exponential kinetic-coast physics for desktop touchpad gestures.
///
/// On Linux Wayland, GTK3 touchpad scrolling (`GDK_SOURCE_TOUCHPAD`) arrives in
/// Flutter as `PointerPanZoomStart`/`Update`/`End` events handled by
/// `Scrollable`'s drag recognizer and its [ScrollPhysics.createBallisticSimulation].
/// Plugging [LenisDesktopScrollPhysics] into `AzuroseScrollBehavior.getScrollPhysics`
/// gives Wayland touchpad flicks the exact same exponential coast
/// (`v / FLING_LAMBDA`, min 120 px/s, max 6000 px/s, stop 24 px/s) as legacy
/// `iced` `smooth_scroll.rs`, while honoring reduced motion (`disableAnimations`).
library;

import 'dart:math' as math;

import 'package:azurose_ui/scroll/lenis_math.dart';
import 'package:flutter/widgets.dart';

/// Analytical exponential-decay ballistic simulation matching iced's Lenis fling.
///
/// Position follows `x(t) = x0 + (v0 / λ) * (1 - e^(-λt))`, clamped to
/// `[minExtent, maxExtent]`, and finishes once speed drops below
/// [lenisFlingStopSpeed] or reaches a scroll boundary.
class LenisBallisticSimulation extends Simulation {
  LenisBallisticSimulation({
    required double position,
    required double velocity,
    required this.minExtent,
    required this.maxExtent,
    this.lambda = lenisFlingLambda,
    this.stopSpeed = lenisFlingStopSpeed,
    this.settlePx = lenisSettlePx,
    super.tolerance,
  }) : _start = position,
       _velocity = velocity
           .clamp(-lenisFlingMaxSpeed, lenisFlingMaxSpeed)
           .toDouble(),
       _travel =
           velocity.clamp(-lenisFlingMaxSpeed, lenisFlingMaxSpeed).toDouble() /
           lambda;

  final double minExtent;
  final double maxExtent;
  final double lambda;
  final double stopSpeed;
  final double settlePx;

  final double _start;
  final double _velocity;
  final double _travel;

  double _unclampedX(double time) {
    if (time <= 0) {
      return _start;
    }
    return _start + _travel * (1.0 - math.exp(-lambda * time));
  }

  bool _hitBoundary(double unclamped) =>
      (_velocity < 0 && unclamped <= minExtent) ||
      (_velocity > 0 && unclamped >= maxExtent);

  @override
  double x(double time) {
    final double raw = _unclampedX(time);
    return raw.clamp(minExtent, maxExtent).toDouble();
  }

  @override
  double dx(double time) {
    if (time <= 0) {
      return _velocity;
    }
    if (_hitBoundary(_unclampedX(time))) {
      return 0.0;
    }
    return _velocity * math.exp(-lambda * time);
  }

  @override
  bool isDone(double time) {
    if (time <= 0) {
      return false;
    }
    final double raw = _unclampedX(time);
    if (_hitBoundary(raw)) {
      return true;
    }
    final double speed = (_velocity * math.exp(-lambda * time)).abs();
    final double remaining = (_start + _travel - raw).abs();
    return speed < stopSpeed || remaining <= settlePx;
  }
}

/// Desktop scroll physics that replaces `ClampingScrollSimulation` with
/// [LenisBallisticSimulation] for touchpad `PointerPanZoom` kinetic coasts.
class LenisDesktopScrollPhysics extends ClampingScrollPhysics {
  const LenisDesktopScrollPhysics({
    this.disableAnimations = false,
    super.parent,
  });

  /// When true (reduced motion), touchpad lifts stop immediately with no coast.
  final bool disableAnimations;

  @override
  LenisDesktopScrollPhysics applyTo(ScrollPhysics? ancestor) =>
      LenisDesktopScrollPhysics(
        disableAnimations: disableAnimations,
        parent: buildParent(ancestor),
      );

  @override
  double get minFlingVelocity => lenisFlingMinSpeed;

  @override
  double get maxFlingVelocity => lenisFlingMaxSpeed;

  @override
  Simulation? createBallisticSimulation(
    ScrollMetrics position,
    double velocity,
  ) {
    if (position.outOfRange) {
      return super.createBallisticSimulation(position, velocity);
    }
    final bool reducedMotion =
        disableAnimations ||
        WidgetsBinding
            .instance
            .platformDispatcher
            .accessibilityFeatures
            .disableAnimations;
    if (reducedMotion || velocity.abs() < minFlingVelocity) {
      return null;
    }
    if ((velocity < 0 && position.pixels <= position.minScrollExtent) ||
        (velocity > 0 && position.pixels >= position.maxScrollExtent)) {
      return null;
    }
    return LenisBallisticSimulation(
      position: position.pixels,
      velocity: velocity,
      minExtent: position.minScrollExtent,
      maxExtent: position.maxScrollExtent,
      tolerance: toleranceFor(position),
    );
  }
}

/// Touch scroll physics for Android/Fuchsia that replaces stock clamping
/// deceleration with [LenisBallisticSimulation] exponential coasting while
/// keeping 1:1 finger tracking and Material 3 stretching overscroll.
class LenisTouchScrollPhysics extends ClampingScrollPhysics {
  const LenisTouchScrollPhysics({
    this.disableAnimations = false,
    super.parent,
  });

  /// When true (reduced motion), touch lifts stop without a kinetic coast.
  final bool disableAnimations;

  @override
  LenisTouchScrollPhysics applyTo(ScrollPhysics? ancestor) =>
      LenisTouchScrollPhysics(
        disableAnimations: disableAnimations,
        parent: buildParent(ancestor),
      );

  @override
  double get minFlingVelocity => lenisTouchFlingMinSpeed;

  @override
  double get maxFlingVelocity => lenisFlingMaxSpeed;

  @override
  Simulation? createBallisticSimulation(
    ScrollMetrics position,
    double velocity,
  ) {
    if (position.outOfRange) {
      return super.createBallisticSimulation(position, velocity);
    }
    final bool reducedMotion =
        disableAnimations ||
        WidgetsBinding
            .instance
            .platformDispatcher
            .accessibilityFeatures
            .disableAnimations;
    if (reducedMotion || velocity.abs() < minFlingVelocity) {
      return null;
    }
    if ((velocity < 0 && position.pixels <= position.minScrollExtent) ||
        (velocity > 0 && position.pixels >= position.maxScrollExtent)) {
      return null;
    }
    return LenisBallisticSimulation(
      position: position.pixels,
      velocity: velocity,
      minExtent: position.minScrollExtent,
      maxExtent: position.maxScrollExtent,
      lambda: lenisTouchFlingLambda,
      tolerance: toleranceFor(position),
    );
  }
}
