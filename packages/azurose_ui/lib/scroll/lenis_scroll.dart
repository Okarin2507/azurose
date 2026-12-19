/// Lenis-style smooth wheel scrolling (legacy iced `smooth_scroll.rs`).
///
/// A mouse-wheel notch moves the target by [lenisStepPx]; every VSync frame
/// closes a fixed share of the remaining distance ([lenisStep]). Rapid notches
/// add onto one target. A [Ticker] runs only while gliding (§7.3), and
/// modified wheels, touchpad pan/zoom, reduced motion and keyboard focus stay
/// on the native path. [ScrollGlideScope] reports active scrolling/gliding.
library;

import 'dart:async';
import 'dart:math' as math;

import 'package:azurose_ui/scroll/lenis_pointer_region.dart';
import 'package:azurose_ui/scroll/scroll_glide_scope.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

export 'package:azurose_ui/scroll/scroll_glide_scope.dart'
    show ScrollGlideScope;

/// Pixels per mouse-wheel notch on the Lenis path.
const double lenisStepPx = 100.0;

/// Exponential damping rate for a wheel-notched glide.
const double lenisLambda = 8.5;

/// Distance at which the glide snaps to the target.
const double lenisSettlePx = 0.5;

/// Movement beyond this is a user drag or programmatic jump: stop gliding.
const double lenisTakeoverPx = 2.0;

/// Largest frame delta fed to [lenisStep].
const double lenisMaxDt = 0.1;

/// How long the hover scope stays active after the glide settles.
const Duration lenisHoverRelease = Duration(milliseconds: 120);

/// Advances a glide from [current] toward [target] by [dtSeconds].
double lenisStep(
  double current,
  double target,
  double dtSeconds, {
  double lambda = lenisLambda,
  double settlePx = lenisSettlePx,
  double maxDt = lenisMaxDt,
}) {
  final double remaining = target - current;
  if (remaining.abs() <= settlePx) {
    return target;
  }
  final double dt = dtSeconds.clamp(0.0, maxDt);
  return current + remaining * (1.0 - math.exp(-lambda * dt));
}

/// Scales a mouse-wheel delta continuously: typical 40–100 px notches map to a
/// smooth 100 px step without discontinuities, while larger deltas pass 1:1 up
/// to the per-event cap.
double lenisWheelDelta(double dy) {
  if (dy == 0) {
    return 0;
  }
  final double abs = dy.abs();
  final double mag = abs <= 40.0
      ? abs * (lenisStepPx / 40.0)
      : abs < lenisStepPx
      ? lenisStepPx
      : abs;
  const double cap = lenisStepPx * 6;
  return (dy.sign * mag).clamp(-cap, cap).toDouble();
}

/// Smooth wheel scrolling for one vertical scrollable on desktop.
class LenisSmoothScroll extends StatefulWidget {
  const LenisSmoothScroll({
    required this.child,
    this.controller,
    this.axisDirection = AxisDirection.down,
    super.key,
  });

  final Widget child;
  final ScrollController? controller;
  final AxisDirection axisDirection;

  @override
  State<LenisSmoothScroll> createState() => _LenisSmoothScrollState();
}

class _LenisSmoothScrollState extends State<LenisSmoothScroll>
    with SingleTickerProviderStateMixin {
  late final Ticker _ticker;
  final ValueNotifier<bool> _gliding = ValueNotifier<bool>(false);
  ScrollPosition? _position;
  Timer? _releaseTimer;
  Duration? _lastElapsed;
  double _current = 0;
  double _target = 0;

  @override
  void initState() {
    super.initState();
    _ticker = createTicker(_onTick);
  }

  ScrollPosition? _resolvePosition() {
    final ScrollController? controller = widget.controller;
    if (controller != null &&
        controller.hasClients &&
        controller.positions.length == 1) {
      return controller.position;
    }
    return null;
  }

  void _handlePointerSignal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent || !mounted) {
      return;
    }
    if (MediaQuery.disableAnimationsOf(context)) {
      return;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    if (keyboard.isShiftPressed ||
        keyboard.isControlPressed ||
        keyboard.isAltPressed ||
        keyboard.isMetaPressed) {
      return;
    }
    if (event.kind != PointerDeviceKind.mouse || event.scrollDelta.dy == 0) {
      return;
    }
    final ScrollPosition? position = _resolvePosition();
    if (position == null ||
        !position.hasContentDimensions ||
        !position.physics.shouldAcceptUserOffset(position)) {
      return;
    }
    final double dy = axisDirectionIsReversed(widget.axisDirection)
        ? -event.scrollDelta.dy
        : event.scrollDelta.dy;
    final double delta = lenisWheelDelta(dy);
    if (delta == 0) {
      return;
    }
    final bool continueGlide =
        _ticker.isActive &&
        identical(_position, position) &&
        (position.pixels - _current).abs() <= lenisTakeoverPx;
    if (_ticker.isActive && !continueGlide) {
      _cancelGlide();
    }
    final double base = continueGlide ? _target : position.pixels;
    final double min = position.minScrollExtent;
    final double max = position.maxScrollExtent;
    final double target = (base + delta).clamp(min, max).toDouble();
    if ((target - base).abs() < 0.001) {
      return;
    }
    GestureBinding.instance.pointerSignalResolver.register(event, (
      PointerSignalEvent resolved,
    ) {
      if (!mounted) {
        return;
      }
      resolved.respond(allowPlatformDefault: false);
      _startGlide(position, target);
    });
  }

  void _startGlide(ScrollPosition position, double target) {
    _releaseTimer?.cancel();
    _releaseTimer = null;
    _position = position;
    _current = position.pixels;
    _target = target;
    _gliding.value = true;
    if (!_ticker.isActive) {
      _lastElapsed = null;
      _ticker.start();
    }
  }

  void _onTick(Duration elapsed) {
    final Duration? last = _lastElapsed;
    _lastElapsed = elapsed;
    final double dt = last == null
        ? 1 / 60
        : (elapsed - last).inMicroseconds / Duration.microsecondsPerSecond;
    final ScrollPosition? position = _position;
    if (!mounted ||
        position == null ||
        !identical(_resolvePosition(), position) ||
        !position.hasContentDimensions) {
      _cancelGlide();
      return;
    }
    if ((position.pixels - _current).abs() > lenisTakeoverPx) {
      _cancelGlide();
      return;
    }
    final double min = position.minScrollExtent;
    final double max = position.maxScrollExtent;
    _target = _target.clamp(min, max).toDouble();
    _current = _current.clamp(min, max).toDouble();
    if (MediaQuery.disableAnimationsOf(context) ||
        (_target - _current).abs() <= lenisSettlePx) {
      _current = _target;
      if ((position.pixels - _current).abs() > 0.001) {
        position.jumpTo(_current);
      }
      _settle();
      return;
    }
    _current = lenisStep(_current, _target, dt).clamp(min, max).toDouble();
    if ((position.pixels - _current).abs() > 0.001) {
      position.jumpTo(_current);
    }
    if (_current == _target) {
      _settle();
    }
  }

  void _settle() {
    _ticker.stop();
    _lastElapsed = null;
    _position = null;
    _releaseTimer?.cancel();
    _releaseTimer = Timer(lenisHoverRelease, () {
      _releaseTimer = null;
      if (!mounted) {
        return;
      }
      _gliding.value = false;
    });
  }

  void _cancelGlide() {
    _releaseTimer?.cancel();
    _releaseTimer = null;
    if (_ticker.isActive) {
      _ticker.stop();
    }
    _lastElapsed = null;
    _position = null;
    _gliding.value = false;
  }

  @override
  void dispose() {
    _releaseTimer?.cancel();
    _ticker.stop();
    _ticker.dispose();
    _gliding.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ScrollGlideTracker(
      external: _gliding,
      child: LenisPointerRegion(
        onPointerSignal: _handlePointerSignal,
        onPointerDown: (PointerDownEvent _) => _cancelGlide(),
        child: widget.child,
      ),
    );
  }
}

/// The app's scroll behavior: Lenis wheel glides on desktop vertical lists and
/// [ScrollGlideScope] tracking everywhere.
class AzuroseScrollBehavior extends MaterialScrollBehavior {
  const AzuroseScrollBehavior();

  static bool _isDesktop(TargetPlatform platform) =>
      platform == TargetPlatform.linux ||
      platform == TargetPlatform.windows ||
      platform == TargetPlatform.macOS;

  @override
  Widget buildScrollbar(
    BuildContext context,
    Widget child,
    ScrollableDetails details,
  ) {
    final bool vertical =
        details.direction == AxisDirection.down ||
        details.direction == AxisDirection.up;
    final Widget decorated = vertical && _isDesktop(getPlatform(context))
        ? LenisSmoothScroll(
            controller: details.controller,
            axisDirection: details.direction,
            child: child,
          )
        : ScrollGlideTracker(child: child);
    return super.buildScrollbar(context, decorated, details);
  }
}
