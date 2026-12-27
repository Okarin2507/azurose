/// The borderless window's controls channel (O-06, WP5.1; raise/hide WP5.8;
/// mini-player window WP5.20b / S12).
///
/// The Linux GTK runner owns the window and exposes its chrome operations on
/// the `azurose/window` method channel: minimise, toggle-maximise, drag-move,
/// the maximised query, raise (show + present), hide (close-to-tray keeps the
/// engine and window object alive, invisible) and enter/exit mini-player mode
/// (resize, keep-above and saved geometry), plus native `windowStateChanged`
/// and `windowVisibilityChanged` pushes so the title bar's maximise/restore glyph
/// and the tray toggle stay true when the window manager (or a keyboard shortcut)
/// changes the state. No `window_manager` package: the runner's GTK calls are
/// the implementation (plan O-06).
///
/// Every call fails soft: on a platform without the channel (tests, Windows
/// before P8) the invoke raises `MissingPluginException` and the control
/// becomes a no-op instead of an error surface. Closing is deliberately not
/// here: the title bar's close button runs the cancelable exit request the
/// shutdown observer handles (close-to-tray decision, then session flush
/// before exit; review r1).
library;

import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Talks to the runner's window channel and tracks the maximised state.
final class WindowControls {
  WindowControls({this._channel = const MethodChannel('azurose/window')});

  final MethodChannel _channel;

  /// Whether the window is maximised; the title bar swaps its glyph on this.
  final ValueNotifier<bool> maximized = ValueNotifier<bool>(false);

  /// Whether the window is shown (not hidden to the tray); the tray Toggle reads it.
  /// Kept true by the runner's visibility pushes and by our own raise/hide calls.
  final ValueNotifier<bool> visible = ValueNotifier<bool>(true);

  bool _listening = false;

  /// Installs the native-event handler once and queries the current state.
  void ensureListener() {
    if (_listening) {
      return;
    }
    _listening = true;
    _channel.setMethodCallHandler(_onNativeCall);
    unawaited(refreshMaximized());
  }

  Future<void> _onNativeCall(MethodCall call) async {
    final Object? arguments = call.arguments;
    if (call.method == 'windowStateChanged' &&
        arguments is Map<dynamic, dynamic>) {
      maximized.value = arguments['maximized'] == true;
    } else if (call.method == 'windowVisibilityChanged' &&
        arguments is Map<dynamic, dynamic>) {
      visible.value = arguments['visible'] == true;
    }
  }

  /// Asks the runner for the current maximised state.
  Future<void> refreshMaximized() async {
    try {
      final bool? value = await _channel.invokeMethod<bool>('isMaximized');
      if (value != null) {
        maximized.value = value;
      }
    } on MissingPluginException {
      // No runner channel (tests, other platforms): keep the last state.
    } on PlatformException catch (error) {
      debugPrint('WindowControls.isMaximized failed: $error');
    }
  }

  /// Minimises the window. A minimised window counts as not shown for the tray
  /// Toggle (review r1): clicking the tray then restores it instead of hiding it.
  /// Mark it not shown immediately before the runner's `window-state-event`
  /// push arrives; de-iconifying via the WM or `raise()` marks it shown again.
  Future<void> minimize() async {
    visible.value = false;
    await _invoke('minimize');
  }

  /// Shows, de-iconifies and presents the window (raise / second launch / tray Show).
  Future<void> raise() async {
    visible.value = true;
    await _invoke('raiseWindow');
  }

  /// Hides the window without closing it (close-to-tray, tray toggle): the engine and
  /// the Flutter view stay alive, playback continues.
  Future<void> hide() async {
    visible.value = false;
    await _invoke('hideWindow');
  }

  /// Hides the window when shown, else raises it (the tray's left-click Toggle).
  Future<void> toggleVisible() => visible.value ? hide() : raise();

  /// Maximises, or restores when already maximised.
  Future<void> toggleMaximized() => _invoke('toggleMaximized');

  /// Starts a title-bar drag move at the given global position.
  Future<void> startMove(double x, double y) => _invoke(
    'startMove',
    <String, int>{'x': x.round(), 'y': y.round(), 'button': 1},
  );

  /// Shrinks the window into the compact always-on-top mini-player card
  /// (WP5.20b, UI state persists the last position via [exitMiniMode]).
  ///
  /// Returns false when the runner channel is unavailable or refused the call;
  /// the soft-failing behaviour matches every other control.
  Future<bool> enterMiniMode({
    int? x,
    int? y,
    int width = 400,
    int height = 122,
  }) async {
    try {
      final bool? entered = await _channel.invokeMethod<bool>(
        'enterMiniMode',
        <String, Object?>{'x': ?x, 'y': ?y, 'width': width, 'height': height},
      );
      final bool ok = entered ?? true;
      if (ok) {
        visible.value = true;
      }
      return ok;
    } on MissingPluginException {
      return false;
    } on PlatformException catch (error) {
      debugPrint('WindowControls.enterMiniMode failed: $error');
      return false;
    }
  }

  /// Restores the main window geometry and returns the mini card's last
  /// `(x, y)` so the caller can persist `ui.mini_x` / `ui.mini_y`.
  Future<({int x, int y})?> exitMiniMode() async {
    try {
      final Object? result = await _channel.invokeMethod<Object?>(
        'exitMiniMode',
      );
      if (result is Map) {
        final Object? x = result['x'];
        final Object? y = result['y'];
        if (x is num && y is num) {
          return (x: x.round(), y: y.round());
        }
      }
      return null;
    } on MissingPluginException {
      return null;
    } on PlatformException catch (error) {
      debugPrint('WindowControls.exitMiniMode failed: $error');
      return null;
    }
  }

  Future<void> _invoke(String method, [Object? arguments]) async {
    try {
      await _channel.invokeMethod<void>(method, arguments);
    } on MissingPluginException {
      // No runner channel: the button is inert on this platform.
    } on PlatformException catch (error) {
      debugPrint('WindowControls.$method failed: $error');
    }
  }

  void dispose() {
    _channel.setMethodCallHandler(null);
    maximized.dispose();
    visible.dispose();
  }
}

/// The window controls for the running app.
final Provider<WindowControls> windowControlsProvider =
    Provider<WindowControls>((Ref ref) {
      final WindowControls controls = WindowControls();
      ref.onDispose(controls.dispose);
      return controls;
    }, name: 'windowControls');
