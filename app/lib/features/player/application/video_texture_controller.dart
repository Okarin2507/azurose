/// Music-video texture lifecycle for the full player (WP10.4).
///
/// The native side owns the texture (Linux `FlPixelBufferTexture`, Android
/// `SurfaceProducer`); this controller only registers it while the full player
/// shows a video and tells the engine when the full player view opens/closes.
/// Nothing is attached, polled or allocated while `ytmVideo.shown` is false.
library;

import 'dart:async';

import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Live decoded-frame readiness and surface-independent aspect ratio reported
/// by the native video texture pump (`frameMetrics` from Linux
/// `azurose_video_texture.cc`).
@immutable
final class VideoFrameMetrics {
  const VideoFrameMetrics({
    required this.width,
    required this.height,
    required this.reported,
    this.reportedAspect,
    this.hasFrameOverride,
  });

  static const VideoFrameMetrics empty = VideoFrameMetrics(
    width: 0,
    height: 0,
    reported: false,
  );

  final int width;
  final int height;
  final double? reportedAspect;
  final bool? hasFrameOverride;

  /// True once the native side has reported at least one metrics update for
  /// the attached session (including `hasFrame: false` while waiting).
  final bool reported;

  bool get hasFrame => hasFrameOverride ?? (width > 0 && height > 0);

  double? get aspect {
    if (!hasFrame) {
      return null;
    }
    final double? explicit = reportedAspect;
    if (explicit != null && explicit.isFinite && explicit > 0) {
      return explicit;
    }
    return width > 0 && height > 0 ? width / height : null;
  }

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is VideoFrameMetrics &&
          other.width == width &&
          other.height == height &&
          other.reported == reported &&
          other.reportedAspect == reportedAspect &&
          other.hasFrameOverride == hasFrameOverride;

  @override
  int get hashCode =>
      Object.hash(width, height, reported, reportedAspect, hasFrameOverride);
}

/// Notifier holding the latest native video frame readiness and aspect ratio.
final class VideoFrameMetricsNotifier extends Notifier<VideoFrameMetrics> {
  /// Ignore sub-1.5% aspect jitter so rounding never triggers layout oscillation.
  static const double _aspectEpsilon = 0.015;

  @override
  VideoFrameMetrics build() => VideoFrameMetrics.empty;

  void update(int width, int height, {bool? hasFrame, double? aspect}) {
    final bool ready = hasFrame ?? (width > 0 && height > 0);
    final double? cleanAspect =
        ready && aspect != null && aspect.isFinite && aspect > 0
        ? aspect
        : (ready && width > 0 && height > 0 ? width / height : null);
    if (state.reported && state.hasFrame == ready) {
      if (!ready) {
        return;
      }
      final double? prevAspect = state.aspect;
      if (cleanAspect == null ||
          (prevAspect != null &&
              (prevAspect - cleanAspect).abs() <= _aspectEpsilon)) {
        return;
      }
    }
    state = VideoFrameMetrics(
      width: ready && width > 0 ? width : 0,
      height: ready && height > 0 ? height : 0,
      reported: true,
      reportedAspect: cleanAspect,
      hasFrameOverride: ready,
    );
  }

  void reset() {
    if (state != VideoFrameMetrics.empty) {
      state = VideoFrameMetrics.empty;
    }
  }
}

/// Live cropped frame metrics from the native video texture (empty when detached).
final NotifierProvider<VideoFrameMetricsNotifier, VideoFrameMetrics>
videoFrameMetricsProvider =
    NotifierProvider<VideoFrameMetricsNotifier, VideoFrameMetrics>(
      VideoFrameMetricsNotifier.new,
      name: 'videoFrameMetrics',
    );

/// Owns the `dev.okarin.azurose/video` attach/setSize/detach lifecycle and the
/// fullscreen `ytmSetVideoView` bridge calls.
final class VideoTextureController extends Notifier<int?> {
  static const MethodChannel _channel = MethodChannel(
    'dev.okarin.azurose/video',
  );

  int _openCount = 0;
  int _epoch = 0;
  int _viewEpoch = 0;
  bool _disposed = false;
  bool _attachInFlight = false;
  bool _attachFailed = false;
  bool _windowVisible = true;
  bool _engineViewOpen = false;
  WindowControls? _windowControls;
  int? _textureId;
  Bridge? _bridge;
  int? _width;
  int? _height;
  YtmVideoInfo _video = YtmVideoInfo.none;

  Bridge get _activeBridge {
    final Bridge? cached = _bridge;
    return cached ?? ref.read(bridgeProvider);
  }

  @override
  int? build() {
    _bridge = ref.read(bridgeProvider);
    _windowControls = ref.read(windowControlsProvider);
    _windowVisible = _windowControls!.visible.value;
    _windowControls!.visible.addListener(_onWindowVisibilityChanged);
    _channel.setMethodCallHandler(_handleNativeCall);
    ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      _syncVideo(next.ytmVideo);
    });
    scheduleMicrotask(() {
      if (!_disposed) {
        _syncVideo(ref.read(projectionProvider).ytmVideo);
      }
    });
    ref.onDispose(() {
      _disposed = true;
      _openCount = 0;
      _epoch++;
      _viewEpoch++;
      _windowControls?.visible.removeListener(_onWindowVisibilityChanged);
      _channel.setMethodCallHandler(null);
      final int? id = _textureId;
      _textureId = null;
      if (id != null) {
        unawaited(_invokeVoid('detach'));
      }
      if (_engineViewOpen) {
        _engineViewOpen = false;
        unawaited(_guard(() => _activeBridge.ytmSetVideoView(false)));
      }
    });
    return null;
  }

  void _onWindowVisibilityChanged() {
    if (_disposed) {
      return;
    }
    final bool next = _windowControls?.visible.value ?? true;
    if (next == _windowVisible) {
      return;
    }
    _windowVisible = next;
    if (!next) {
      if (_textureId != null || _attachInFlight) {
        unawaited(_detachTexture());
      }
      if (_engineViewOpen) {
        _engineViewOpen = false;
        unawaited(_guard(() => _activeBridge.ytmSetVideoView(false)));
      }
    } else if (_openCount > 0) {
      _attachFailed = false;
      _syncVideo(_video);
      if (!_engineViewOpen) {
        _engineViewOpen = true;
        unawaited(_guard(() => _activeBridge.ytmSetVideoView(true)));
      }
    }
  }

  Future<Object?> _handleNativeCall(MethodCall call) async {
    if (_disposed || call.method != 'frameMetrics') {
      return null;
    }
    if (_textureId == null || !_video.shown) {
      return null;
    }
    final Object? args = call.arguments;
    if (args is Map<Object?, Object?>) {
      final int width = (args['width'] as num?)?.toInt() ?? 0;
      final int height = (args['height'] as num?)?.toInt() ?? 0;
      final bool? hasFrame = args['hasFrame'] as bool?;
      final double? aspect = (args['aspect'] as num?)?.toDouble();
      ref
          .read(videoFrameMetricsProvider.notifier)
          .update(width, height, hasFrame: hasFrame, aspect: aspect);
    }
    return null;
  }

  /// Fullscreen mounted/visible: look up the current track's music video.
  Future<void> openView() async {
    _openCount++;
    _viewEpoch++;
    if (_openCount > 1) {
      return;
    }
    _attachFailed = false;
    if (!_windowVisible) {
      return;
    }
    _syncVideo(_video);
    _engineViewOpen = true;
    await _guard(() => _activeBridge.ytmSetVideoView(true));
  }

  /// Fullscreen closed/disposed: detach the texture and tell the engine.
  Future<void> closeView() async {
    if (_openCount == 0) {
      return;
    }
    _openCount--;
    final int viewEpoch = ++_viewEpoch;
    if (_openCount > 0) {
      return;
    }
    // Called from widget dispose, where Riverpod forbids synchronous state
    // updates: yield one microtask before touching the notifier state.
    await Future<void>.value();
    if (_disposed || _openCount > 0 || viewEpoch != _viewEpoch) {
      return;
    }
    await _detachTexture();
    if (_disposed || _openCount > 0 || viewEpoch != _viewEpoch) {
      if (!_disposed && _openCount > 0 && _windowVisible && _video.shown) {
        _syncVideo(_video);
      }
      return;
    }
    if (_engineViewOpen) {
      _engineViewOpen = false;
      await _guard(() => _activeBridge.ytmSetVideoView(false));
    }
  }

  /// Cover / Video toggle (`ytmSetVideoActive`).
  Future<void> setVideoActive(bool on) async {
    await _guard(() => _activeBridge.ytmSetVideoActive(on));
  }

  void _syncVideo(YtmVideoInfo video) {
    _video = video;
    if (video.shown && _openCount > 0 && _windowVisible) {
      if (_textureId == null && !_attachInFlight && !_attachFailed) {
        _attachTexture();
      }
    } else {
      _attachFailed = false;
      if (_textureId != null || _attachInFlight) {
        unawaited(_detachTexture());
      }
    }
  }

  void _attachTexture() {
    _attachInFlight = true;
    final int epoch = _epoch;
    unawaited(() async {
      int? id;
      try {
        id = await _channel.invokeMethod<int>('attach');
      } on MissingPluginException {
        id = null;
      } on PlatformException {
        id = null;
      } on Object catch (error) {
        debugPrint('VideoTextureController.attach failed: $error');
        id = null;
      }
      if (_disposed) {
        _attachInFlight = false;
        if (id != null) {
          unawaited(_invokeVoid('detach'));
        }
        return;
      }
      _attachInFlight = false;
      if (epoch != _epoch || !_video.shown || _openCount == 0 || !_windowVisible) {
        if (id != null) {
          await _invokeVoid('detach');
        }
        if (!_disposed && _video.shown && _openCount > 0 && _windowVisible) {
          _syncVideo(_video);
        }
        return;
      }
      if (id == null) {
        _attachFailed = true;
        return;
      }
      _textureId = id;
      ref.read(videoFrameMetricsProvider.notifier).reset();
      state = id;
      final int? width = _width;
      final int? height = _height;
      if (width != null && height != null && width > 0 && height > 0) {
        await _invokeVoid('setSize', <String, Object>{
          'width': width,
          'height': height,
        });
      }
    }());
  }

  Future<void> _detachTexture() async {
    _epoch++;
    final int? id = _textureId;
    if (id != null) {
      _textureId = null;
      if (!_disposed) {
        ref.read(videoFrameMetricsProvider.notifier).reset();
        state = null;
      }
      await _invokeVoid('detach');
    }
  }

  /// Reports the physical pixel size of the texture to the native renderer,
  /// quantized to 8 px steps so tiny layout/DPI rounding never spams mpv.
  Future<void> setSize(int width, int height) async {
    if (width <= 0 || height <= 0) {
      return;
    }
    final int clampedWidth = (((width + 4) ~/ 8) * 8).clamp(16, 16384);
    final int clampedHeight = (((height + 4) ~/ 8) * 8).clamp(16, 16384);
    if (_width == clampedWidth && _height == clampedHeight) {
      return;
    }
    _width = clampedWidth;
    _height = clampedHeight;
    if (_textureId != null) {
      await _invokeVoid('setSize', <String, Object>{
        'width': clampedWidth,
        'height': clampedHeight,
      });
    }
  }

  Future<void> _guard(Future<void> Function() action) async {
    try {
      await action();
    } on Object catch (error) {
      debugPrint('VideoTextureController bridge call failed: $error');
    }
  }

  Future<void> _invokeVoid(String method, [Map<String, Object>? args]) async {
    try {
      await _channel.invokeMethod<void>(method, args);
    } on MissingPluginException {
      // Widget tests and platforms without the native video channel.
    } on PlatformException {
      // The native side could not complete the call; fall back to the cover.
    } on Object catch (error) {
      debugPrint('VideoTextureController.$method failed: $error');
    }
  }
}

/// The current native texture id, or null while no video texture is attached.
final NotifierProvider<VideoTextureController, int?>
videoTextureControllerProvider = NotifierProvider<VideoTextureController, int?>(
  VideoTextureController.new,
  name: 'videoTexture',
);
