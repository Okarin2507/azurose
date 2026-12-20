/// Continuous [ScrollActivity] drivers for Lenis smooth scrolling.
///
/// A [LenisScrollActivity] owns one [Ticker] that closes the distance to its
/// target with exponential damping. Calling [retarget] extends the same
/// activity instead of replacing it, so rapid wheel notches produce one
/// `ScrollStart`/`ScrollEnd` pair and one continuous glide. A
/// [LenisTrackpadActivity] applies 1:1 trackpad deltas through `setPixels`
/// without a ticker.
library;

import 'dart:math' as math;

import 'package:azurose_ui/scroll/lenis_math.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

/// One VSync-driven glide for one [ScrollPosition] on the Lenis path.
class LenisScrollActivity extends ScrollActivity {
  LenisScrollActivity({
    required ScrollActivityDelegate delegate,
    required this.position,
    required TickerProvider vsync,
    required double target,
    required double lambda,
    required bool isFling,
    required bool Function() isAnimationsDisabled,
    required VoidCallback onSettled,
    required VoidCallback onDisposed,
  }) : _current = position.pixels,
       super(delegate) {
    _target = target;
    _lambda = lambda;
    _isFling = isFling;
    _isAnimationsDisabled = isAnimationsDisabled;
    _onSettled = onSettled;
    _onDisposed = onDisposed;
    _ticker = vsync.createTicker(_onTick)..start();
  }

  /// The scroll position this glide drives.
  final ScrollPosition position;

  late final bool Function() _isAnimationsDisabled;
  late final VoidCallback _onSettled;
  late final VoidCallback _onDisposed;
  late final Ticker _ticker;
  double _current;
  late double _target;
  late double _lambda;
  late bool _isFling;
  bool _disposed = false;
  Duration? _lastElapsed;

  @override
  bool get isScrolling => true;

  @override
  bool get shouldIgnorePointer => false;

  @override
  double get velocity => _disposed ? 0.0 : (_target - _current) * _lambda;

  /// The offset this glide is heading for.
  double get target => _target;

  /// Whether this glide is a touchpad kinetic coast.
  bool get isFling => _isFling;

  /// Updates the destination and damping of the running glide in place.
  void retarget(double newTarget, {double? lambda, bool? isFling}) {
    if (_disposed) {
      return;
    }
    _target = newTarget;
    if (lambda != null) {
      _lambda = lambda;
    }
    if (isFling != null) {
      _isFling = isFling;
    }
  }

  void _onTick(Duration elapsed) {
    if (_disposed) {
      return;
    }
    if (!position.hasContentDimensions || !position.hasPixels) {
      _settleAndIdle();
      return;
    }
    final Duration? last = _lastElapsed;
    _lastElapsed = elapsed;
    final double dt = last == null
        ? _initialFrameDt()
        : (elapsed - last).inMicroseconds / Duration.microsecondsPerSecond;
    final double min = position.minScrollExtent;
    final double max = position.maxScrollExtent;
    _target = _target.clamp(min, max).toDouble();
    _current = position.pixels.clamp(min, max).toDouble();
    if (_isAnimationsDisabled() ||
        (_target - _current).abs() <= lenisSettlePx) {
      _current = _target;
      delegate.setPixels(_target);
      _settleAndIdle();
      return;
    }
    _current = lenisStep(
      _current,
      _target,
      dt,
      lambda: _lambda,
    ).clamp(min, max).toDouble();
    // A fling's speed is λ·remaining: once that is a crawl, stop on a whole
    // pixel, unless coasting into an end where the wheel's pace reaches it.
    if (_isFling &&
        _lambda * (_target - _current).abs() < lenisFlingStopSpeed) {
      if (_target <= min || _target >= max) {
        _lambda = math.max(_lambda, lenisLambda);
      } else {
        _target = _current.roundToDouble().clamp(min, max).toDouble();
        _current = _target;
        delegate.setPixels(_target);
        _settleAndIdle();
        return;
      }
    }
    delegate.setPixels(_current);
    if (_current == _target) {
      _settleAndIdle();
    }
  }

  double _initialFrameDt() {
    final Iterable<dynamic> views =
        WidgetsBinding.instance.platformDispatcher.views;
    if (views.isEmpty) {
      return 1 / 60;
    }
    final double rr =
        WidgetsBinding.instance.platformDispatcher.views.first.display.refreshRate;
    if (rr.isFinite && rr >= 30.0 && rr <= 480.0) {
      return 1.0 / rr;
    }
    return 1 / 60;
  }

  void _settleAndIdle() {
    if (_disposed) {
      return;
    }
    _onSettled();
    delegate.goIdle();
  }

  @override
  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    _ticker.stop();
    _ticker.dispose();
    _onDisposed();
    super.dispose();
  }
}

/// Direct 1:1 trackpad scrolling without a ticker.
///
/// Each trackpad delta calls [scrollBy], which moves the position through
/// `setPixels` inside this active scrolling activity instead of restarting a
/// `jumpTo()` per event, so scroll notifications and the scrollbar timer see
/// one continuous gesture.
class LenisTrackpadActivity extends ScrollActivity {
  LenisTrackpadActivity({
    required ScrollActivityDelegate delegate,
    required this.position,
    required this.onDisposed,
  }) : super(delegate);

  /// The scroll position this activity drives.
  final ScrollPosition position;

  /// Called once when the activity is disposed.
  final VoidCallback onDisposed;

  bool _disposed = false;

  @override
  bool get isScrolling => true;

  @override
  bool get shouldIgnorePointer => false;

  @override
  double get velocity => 0.0;

  /// Moves the position by [delta] logical pixels, clamped to the extents.
  void scrollBy(double delta) {
    if (_disposed || !position.hasContentDimensions || !position.hasPixels) {
      return;
    }
    final double min = position.minScrollExtent;
    final double max = position.maxScrollExtent;
    final double target = (position.pixels + delta).clamp(min, max).toDouble();
    if (target != position.pixels) {
      delegate.setPixels(target);
    }
  }

  @override
  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    onDisposed();
    super.dispose();
  }
}
