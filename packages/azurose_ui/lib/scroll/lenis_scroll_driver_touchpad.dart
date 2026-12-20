part of 'lenis_scroll_driver.dart';

extension _LenisTouchpadDriver on LenisScrollDriver {
  void _handleTrackpad(
    PointerScrollEvent event,
    ScrollPositionWithSingleContext position,
  ) {
    final Offset raw = event.scrollDelta;
    if (raw.dx == 0 && raw.dy == 0) {
      // Wayland's lift stop event: a zero delta on both axes.
      if (_touch.isEmpty) {
        return;
      }
      _claim(
        event,
        () => _liftTrackpad(position, event.timeStamp, explicitStop: true),
      );
      return;
    }
    if (raw.dy == 0) {
      return; // Purely horizontal stroke: let the native path handle it.
    }
    final double dy = _axisDelta(raw.dy);
    final double next = (position.pixels + dy)
        .clamp(position.minScrollExtent, position.maxScrollExtent)
        .toDouble();
    if (next == position.pixels) {
      return;
    }
    _claim(event, () => _applyTrackpad(position, dy, event.timeStamp));
  }

  void _applyTrackpad(
    ScrollPositionWithSingleContext position,
    double dy,
    Duration timestamp,
  ) {
    _releaseTimer?.cancel();
    _releaseTimer = null;
    _trackpadLiftTimer?.cancel();
    _trackpadLiftTimer = null;
    final LenisScrollActivity? oldGlide = _glide;
    _glide = null;
    if (oldGlide != null && !identical(oldGlide.position, position)) {
      _stopPosition(oldGlide.position);
    }
    final LenisTrackpadActivity? existing = _trackpad;
    if (existing != null && !identical(existing.position, position)) {
      _trackpad = null;
      _stopPosition(existing.position);
    }
    if (_trackpad == null || !identical(_trackpad!.position, position)) {
      late final LenisTrackpadActivity activity;
      activity = LenisTrackpadActivity(
        delegate: position,
        position: position,
        onDisposed: () {
          if (!identical(_trackpad, activity)) {
            return;
          }
          _trackpad = null;
          _cancelTimers();
          _touch.clear();
          _stopGliding();
        },
      );
      _trackpad = activity;
      position.beginActivity(activity);
    }
    _trackpad!.scrollBy(dy);
    _touch.removeWhere(
      (LenisTouchSample sample) =>
          sample.at > timestamp || timestamp - sample.at > lenisVelocityWindow,
    );
    _touch.add(LenisTouchSample(at: timestamp, dy: dy));
    gliding.value = true;
    _trackpadLiftTimer = Timer(lenisTrackpadLiftDelay, () {
      _trackpadLiftTimer = null;
      if (!isActive() ||
          _touch.isEmpty ||
          !identical(_trackpad?.position, position)) {
        return;
      }
      _liftTrackpad(position, _touch.last.at, explicitStop: false);
    });
  }

  void _liftTrackpad(
    ScrollPositionWithSingleContext position,
    Duration now, {
    required bool explicitStop,
  }) {
    _trackpadLiftTimer?.cancel();
    _trackpadLiftTimer = null;
    final List<LenisTouchSample> samples = List<LenisTouchSample>.of(_touch);
    _touch.clear();
    final double velocity = lenisReleaseVelocity(
      samples,
      now,
      requireRecent: explicitStop,
    );
    final double min = position.minScrollExtent;
    final double max = position.maxScrollExtent;
    if (!isAnimationsDisabled() &&
        position.hasContentDimensions &&
        max > min &&
        velocity.abs() >= lenisFlingMinSpeed) {
      final double distance = velocity / lenisFlingLambda;
      final double target = (position.pixels + distance)
          .clamp(min, max)
          .toDouble();
      if ((target - position.pixels).abs() > lenisSettlePx) {
        _applyGlide(position, target, lambda: lenisFlingLambda, isFling: true);
        return;
      }
    }
    final LenisTrackpadActivity? trackpad = _trackpad;
    if (trackpad != null && identical(trackpad.position, position)) {
      _trackpad = null;
      position.goIdle();
    }
    if (explicitStop) {
      _cancelTimers();
      _stopGliding();
    } else {
      final Duration delay = lenisTouchHoverHold - lenisTrackpadLiftDelay;
      _scheduleRelease(delay.isNegative ? Duration.zero : delay);
    }
  }
}
