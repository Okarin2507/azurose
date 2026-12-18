/// Music-video texture lifecycle for the full player (WP10.4).
///
/// The native side owns the texture (Linux `FlPixelBufferTexture`, Android
/// `SurfaceProducer`); this controller only registers it while the full player
/// shows a video and tells the engine when the full player view opens/closes.
/// Nothing is attached, polled or allocated while `ytmVideo.shown` is false.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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
      final int? id = _textureId;
      _textureId = null;
      if (id != null) {
        unawaited(_invokeVoid('detach'));
      }
    });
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
    _syncVideo(_video);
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
      if (!_disposed && _openCount > 0 && _video.shown) {
        _syncVideo(_video);
      }
      return;
    }
    await _guard(() => _activeBridge.ytmSetVideoView(false));
  }

  /// Cover / Video toggle (`ytmSetVideoActive`).
  Future<void> setVideoActive(bool on) async {
    await _guard(() => _activeBridge.ytmSetVideoActive(on));
  }

  void _syncVideo(YtmVideoInfo video) {
    _video = video;
    if (video.shown && _openCount > 0) {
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
      if (epoch != _epoch || !_video.shown || _openCount == 0) {
        if (id != null) {
          await _invokeVoid('detach');
        }
        if (!_disposed && _video.shown && _openCount > 0) {
          _syncVideo(_video);
        }
        return;
      }
      if (id == null) {
        _attachFailed = true;
        return;
      }
      _textureId = id;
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
        state = null;
      }
      await _invokeVoid('detach');
    }
  }

  /// Reports the physical pixel size of the texture to the native renderer.
  Future<void> setSize(int width, int height) async {
    if (width <= 0 || height <= 0) {
      return;
    }
    final int clampedWidth = width.clamp(1, 16384);
    final int clampedHeight = height.clamp(1, 16384);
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
