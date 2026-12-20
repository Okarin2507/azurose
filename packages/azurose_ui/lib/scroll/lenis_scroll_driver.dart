/// Input and activity driver for [LenisSmoothScroll].
///
/// Owns the active wheel glide, direct trackpad activity, touchpad velocity
/// buffer and lift/hover timers. Kept separate so the widget file stays small.
library;

import 'dart:async';

import 'package:azurose_ui/scroll/lenis_math.dart';
import 'package:azurose_ui/scroll/lenis_scroll_activity.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

part 'lenis_scroll_driver_touchpad.dart';

/// Drives smooth wheel and touchpad scrolling for one scrollable.
class LenisScrollDriver {
  LenisScrollDriver({
    required this.vsync,
    required this.axisDirection,
    required this.isAnimationsDisabled,
    required this.isActive,
  });

  /// Ticker provider used by wheel glides.
  final TickerProvider vsync;

  /// The widget's current scroll axis direction.
  final AxisDirection Function() axisDirection;

  /// Whether reduced motion is active.
  final bool Function() isAnimationsDisabled;

  /// Whether the owning state is still mounted.
  final bool Function() isActive;

  /// Whether a glide or touchpad movement is active (for hover suppression).
  final ValueNotifier<bool> gliding = ValueNotifier<bool>(false);

  final List<LenisTouchSample> _touch = <LenisTouchSample>[];
  LenisScrollActivity? _glide;
  LenisTrackpadActivity? _trackpad;
  Timer? _releaseTimer;
  Timer? _trackpadLiftTimer;

  /// Handles a scroll event aimed at [position].
  void handlePointerSignal(PointerScrollEvent event, ScrollPosition? position) {
    if (position is! ScrollPositionWithSingleContext) {
      return;
    }
    if (!position.hasContentDimensions ||
        !position.physics.shouldAcceptUserOffset(position)) {
      return;
    }
    if (event.kind == PointerDeviceKind.trackpad) {
      _handleTrackpad(event, position);
    } else if (event.kind == PointerDeviceKind.mouse) {
      _handleWheel(event, position);
    }
  }

  double _axisDelta(double dy) =>
      axisDirectionIsReversed(axisDirection()) ? -dy : dy;

  void _claim(PointerScrollEvent event, void Function() action) {
    GestureBinding.instance.pointerSignalResolver.register(event, (
      PointerSignalEvent resolved,
    ) {
      if (!isActive()) {
        return;
      }
      if (resolved is PointerScrollEvent) {
        resolved.respond(allowPlatformDefault: false);
      }
      action();
    });
  }

  void _handleWheel(
    PointerScrollEvent event,
    ScrollPositionWithSingleContext position,
  ) {
    final double delta = lenisWheelDelta(_axisDelta(event.scrollDelta.dy));
    if (delta == 0) {
      return;
    }
    final LenisScrollActivity? active = _glide;
    final bool continueGlide =
        active != null && identical(active.position, position);
    final double base = continueGlide ? active.target : position.pixels;
    final double target = (base + delta)
        .clamp(position.minScrollExtent, position.maxScrollExtent)
        .toDouble();
    if ((target - base).abs() < 0.001) {
      return;
    }
    _claim(
      event,
      () => _applyGlide(position, target, lambda: lenisLambda, isFling: false),
    );
  }

  void _applyGlide(
    ScrollPositionWithSingleContext position,
    double target, {
    required double lambda,
    required bool isFling,
  }) {
    _releaseTimer?.cancel();
    _releaseTimer = null;
    _trackpadLiftTimer?.cancel();
    _trackpadLiftTimer = null;
    _touch.clear();
    final LenisScrollActivity? existing = _glide;
    if (existing != null && identical(existing.position, position)) {
      existing.retarget(target, lambda: lambda, isFling: isFling);
      gliding.value = true;
      return;
    }
    if (existing != null) {
      _glide = null;
      _stopPosition(existing.position);
    }
    final LenisTrackpadActivity? oldTrackpad = _trackpad;
    _trackpad = null;
    if (oldTrackpad != null && !identical(oldTrackpad.position, position)) {
      _stopPosition(oldTrackpad.position);
    }
    late final LenisScrollActivity activity;
    activity = LenisScrollActivity(
      delegate: position,
      position: position,
      vsync: vsync,
      target: target,
      lambda: lambda,
      isFling: isFling,
      isAnimationsDisabled: isAnimationsDisabled,
      onSettled: () {
        if (!identical(_glide, activity)) {
          return;
        }
        _glide = null;
        _scheduleRelease(lenisHoverRelease);
      },
      onDisposed: () {
        if (!identical(_glide, activity)) {
          return;
        }
        _glide = null;
        _cancelTimers();
        _touch.clear();
        _stopGliding();
      },
    );
    _glide = activity;
    position.beginActivity(activity);
    gliding.value = true;
  }

  void _scheduleRelease(Duration delay) {
    _releaseTimer?.cancel();
    _releaseTimer = Timer(delay, () {
      _releaseTimer = null;
      if (isActive()) {
        gliding.value = false;
      }
    });
  }

  void _stopPosition(ScrollPosition position) {
    if (position is ScrollPositionWithSingleContext) {
      position.goIdle();
    }
  }

  void _stopGliding() {
    if (gliding.value) {
      gliding.value = false;
    }
  }

  void _cancelTimers() {
    _trackpadLiftTimer?.cancel();
    _trackpadLiftTimer = null;
    _releaseTimer?.cancel();
    _releaseTimer = null;
  }

  /// Stops any glide or trackpad movement and releases hover immediately.
  void cancelAll() {
    _cancelTimers();
    _touch.clear();
    final LenisScrollActivity? glide = _glide;
    final LenisTrackpadActivity? trackpad = _trackpad;
    _glide = null;
    _trackpad = null;
    _stopGliding();
    final ScrollPosition? position = glide?.position ?? trackpad?.position;
    if (position != null) {
      _stopPosition(position);
    }
  }

  /// Stops any activity without notifying an unmounting tree, then disposes.
  void dispose() {
    _cancelTimers();
    _touch.clear();
    final LenisScrollActivity? glide = _glide;
    final LenisTrackpadActivity? trackpad = _trackpad;
    _glide = null;
    _trackpad = null;
    _stopGliding();
    final ScrollPosition? position = glide?.position ?? trackpad?.position;
    if (position is ScrollPositionWithSingleContext &&
        position.context.notificationContext != null) {
      position.goIdle();
    } else {
      glide?.dispose();
      trackpad?.dispose();
    }
    gliding.dispose();
  }
}
