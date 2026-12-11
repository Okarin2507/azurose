import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// WP1.3 borderless-window probe. With `AZUROSE_SPIKE_BORDERLESS=1` the runner drops the GTK
/// decorations and this widget provides the title bar (drag, double-click maximize, window
/// buttons) and 6 px resize edges, all through the `azurose/window` channel.
class WindowChrome {
  static const channel = MethodChannel('azurose/window');

  static Future<bool> isBorderless() async =>
      (await channel.invokeMethod<bool>('isBorderless')) ?? false;

  static void call(String method, [Object? args]) {
    channel.invokeMethod<void>(method, args);
  }
}

class BorderlessFrame extends StatelessWidget {
  const BorderlessFrame({super.key, required this.child});

  final Widget child;

  static const _edge = 6.0;

  Widget _resize(String edge, MouseCursor cursor) => MouseRegion(
    cursor: cursor,
    child: GestureDetector(
      behavior: HitTestBehavior.translucent,
      onPanStart: (_) => WindowChrome.call('startResize', edge),
    ),
  );

  @override
  Widget build(BuildContext context) {
    return Stack(
      children: [
        Positioned.fill(child: child),
        Positioned(
          left: _edge,
          right: _edge,
          top: 0,
          height: _edge,
          child: _resize('n', SystemMouseCursors.resizeUp),
        ),
        Positioned(
          left: _edge,
          right: _edge,
          bottom: 0,
          height: _edge,
          child: _resize('s', SystemMouseCursors.resizeDown),
        ),
        Positioned(
          top: _edge,
          bottom: _edge,
          left: 0,
          width: _edge,
          child: _resize('w', SystemMouseCursors.resizeLeft),
        ),
        Positioned(
          top: _edge,
          bottom: _edge,
          right: 0,
          width: _edge,
          child: _resize('e', SystemMouseCursors.resizeRight),
        ),
        Positioned(
          left: 0,
          top: 0,
          width: _edge,
          height: _edge,
          child: _resize('nw', SystemMouseCursors.resizeUpLeft),
        ),
        Positioned(
          right: 0,
          top: 0,
          width: _edge,
          height: _edge,
          child: _resize('ne', SystemMouseCursors.resizeUpRight),
        ),
        Positioned(
          left: 0,
          bottom: 0,
          width: _edge,
          height: _edge,
          child: _resize('sw', SystemMouseCursors.resizeDownLeft),
        ),
        Positioned(
          right: 0,
          bottom: 0,
          width: _edge,
          height: _edge,
          child: _resize('se', SystemMouseCursors.resizeDownRight),
        ),
      ],
    );
  }
}

/// Wraps an app-bar title area so dragging it moves the window.
class DragToMove extends StatelessWidget {
  const DragToMove({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      onPanStart: (_) => WindowChrome.call('startMove'),
      onDoubleTap: () => WindowChrome.call('toggleMaximize'),
      child: child,
    );
  }
}

/// Minimize / maximize / close, shown only when borderless.
class WindowButtons extends StatelessWidget {
  const WindowButtons({super.key});

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        IconButton(
          tooltip: 'Minimize',
          onPressed: () => WindowChrome.call('minimize'),
          icon: const Icon(Icons.minimize),
        ),
        IconButton(
          tooltip: 'Maximize',
          onPressed: () => WindowChrome.call('toggleMaximize'),
          icon: const Icon(Icons.crop_square),
        ),
        IconButton(
          tooltip: 'Close',
          onPressed: () => WindowChrome.call('close'),
          icon: const Icon(Icons.close),
        ),
      ],
    );
  }
}
