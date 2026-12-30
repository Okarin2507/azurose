/// Pure math and constants for Lenis smooth scrolling.
///
/// Mirrors `legacy/desktop-iced/src/ui/smooth_scroll.rs`: mouse-wheel
/// exponential smoothing (`STEP`, `LAMBDA`, `SETTLE_PX`, `MAX_DT`) and the
/// touchpad kinetic-fling velocity filter (`FLING_LAMBDA`, `FLING_MIN_SPEED`,
/// `FLING_MAX_SPEED`, `FLING_STOP_SPEED`, `VELOCITY_WINDOW`,
/// `REST_BEFORE_LIFT`).
library;

import 'dart:math' as math;

/// Pixels per mouse-wheel notch on the Lenis path.
const double lenisStepPx = 100.0;

/// Exponential damping rate for a wheel-notched glide.
const double lenisLambda = 8.5;

/// Distance at which the glide snaps to the target.
const double lenisSettlePx = 0.5;

/// Largest frame delta fed to [lenisStep].
const double lenisMaxDt = 0.1;

/// How long the hover scope stays active after the glide settles.
const Duration lenisHoverRelease = Duration(milliseconds: 120);

/// How fast a touchpad fling slows down: a fling coasts `v / lambda` pixels.
const double lenisFlingLambda = 3.2;

/// Exponential damping rate for mobile touch flings (slightly longer glide).
const double lenisTouchFlingLambda = 3.0;

/// Release speeds below this (px/s) stop where the fingers left the list.
const double lenisFlingMinSpeed = 120.0;

/// Minimum touch fling velocity (px/s) before a Lenis mobile coast engages.
const double lenisTouchFlingMinSpeed = 80.0;

/// Caps a fling at 6000 / 3.2 ≈ 1900 px of coast.
const double lenisFlingMaxSpeed = 6000.0;

/// A fling ends once it moves slower than this (px/s).
const double lenisFlingStopSpeed = 24.0;

/// Touchpad deltas that count toward the release velocity.
const Duration lenisVelocityWindow = Duration(milliseconds: 100);

/// Fingers that rested this long before lifting don't fling.
const Duration lenisRestBeforeLift = Duration(milliseconds: 50);

/// Hover stays suppressed this long after the last touchpad delta without a
/// zero-delta lift event.
const Duration lenisTouchHoverHold = Duration(milliseconds: 150);

/// Debounce before an implicit touchpad lift on platforms without a stop event.
const Duration lenisTrackpadLiftDelay = Duration(milliseconds: 55);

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

/// Scales a mouse-wheel delta continuously: typical 40–80 px single notches
/// (Windows 40, Linux X11 53, Linux Wayland 79.5) map to one 100 px step,
/// fractional ticks scale linearly up to 40 px, and multi-notch coalesced
/// events (> 80 px) scale linearly at `lenisStepPx / 80` up to the cap.
double lenisWheelDelta(double dy) {
  if (dy == 0) {
    return 0;
  }
  final double abs = dy.abs();
  final double mag = abs <= 40.0
      ? abs * (lenisStepPx / 40.0)
      : abs <= 80.0
      ? lenisStepPx
      : abs * (lenisStepPx / 80.0);
  const double cap = lenisStepPx * 6;
  return (dy.sign * mag).clamp(-cap, cap).toDouble();
}

/// One touchpad delta sample for the kinetic release-velocity window.
class LenisTouchSample {
  const LenisTouchSample({required this.at, required this.dy});

  /// Event timestamp of the sample.
  final Duration at;

  /// Vertical pixel delta (positive scrolls the content down).
  final double dy;
}

/// The fingers' release speed (px/s) from [touch] at [now], matching iced.
///
/// Each delta is the move since the previous one, so the oldest delta in the
/// window happened before the span measured from it: the speed is the later
/// deltas over that span. A single delta gives no speed. When [requireRecent]
/// is true, fingers that rested longer than [lenisRestBeforeLift] return 0.
double lenisReleaseVelocity(
  List<LenisTouchSample> touch,
  Duration now, {
  bool requireRecent = true,
}) {
  if (touch.isEmpty) {
    return 0;
  }
  final Duration sinceNewest = now - touch.last.at;
  if (requireRecent && sinceNewest > lenisRestBeforeLift) {
    return 0;
  }
  final List<LenisTouchSample> recent = touch
      .where(
        (LenisTouchSample sample) =>
            now >= sample.at && now - sample.at <= lenisVelocityWindow,
      )
      .toList(growable: false);
  if (recent.length < 2) {
    return 0;
  }
  double sum = 0;
  for (int i = 1; i < recent.length; i++) {
    sum += recent[i].dy;
  }
  final double spanSeconds = math.max(
    (recent.last.at - recent.first.at).inMicroseconds /
        Duration.microsecondsPerSecond,
    1 / 60,
  );
  return (sum / spanSeconds)
      .clamp(-lenisFlingMaxSpeed, lenisFlingMaxSpeed)
      .toDouble();
}
