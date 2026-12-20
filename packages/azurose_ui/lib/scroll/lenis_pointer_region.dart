/// Pointer signal capture helper for [LenisSmoothScroll].
///
/// Inserts the Lenis listener just before its Scrollable's native wheel
/// listener in the hit-test path, so the pointer-signal resolver sees Lenis
/// before the native abrupt jump while nested scrollables still get their own
/// inner listener first.
library;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

/// Pointer listener wrapper around one Scrollable's internal listener.
class LenisPointerRegion extends SingleChildRenderObjectWidget {
  const LenisPointerRegion({
    required this.onPointerSignal,
    required this.onPointerDown,
    required this.onPointerPanZoomStart,
    required super.child,
    super.key,
  });

  final PointerSignalEventListener onPointerSignal;
  final PointerDownEventListener onPointerDown;
  final PointerPanZoomStartEventListener onPointerPanZoomStart;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      RenderLenisPointerRegion(
        onPointerSignal: onPointerSignal,
        onPointerDown: onPointerDown,
        onPointerPanZoomStart: onPointerPanZoomStart,
      );

  @override
  void updateRenderObject(
    BuildContext context,
    RenderLenisPointerRegion renderObject,
  ) {
    renderObject
      ..onPointerSignal = onPointerSignal
      ..onPointerDown = onPointerDown
      ..onPointerPanZoomStart = onPointerPanZoomStart;
  }
}

class _LenisHitTestResult extends BoxHitTestResult {
  _LenisHitTestResult(super.result, this._owner, this._position) : super.wrap();

  final RenderLenisPointerRegion _owner;
  final Offset _position;
  bool inserted = false;

  @override
  void add(HitTestEntry entry) {
    if (!inserted && identical(entry.target, _owner._nativeSignalListener())) {
      inserted = true;
      super.add(BoxHitTestEntry(_owner, _position));
    }
    super.add(entry);
  }
}

class RenderLenisPointerRegion extends RenderPointerListener {
  RenderLenisPointerRegion({
    required super.onPointerSignal,
    required super.onPointerDown,
    required super.onPointerPanZoomStart,
  });

  RenderObject? _cachedSignalListener;

  /// The Scrollable's own wheel listener (the outermost listener with a
  /// pointer-signal callback under this Lenis region).
  RenderObject? _nativeSignalListener() {
    final RenderObject? cached = _cachedSignalListener;
    if (cached != null && cached.attached) {
      return cached;
    }
    RenderPointerListener? found;
    void visit(RenderObject node) {
      if (found != null) {
        return;
      }
      if (node is RenderPointerListener && node.onPointerSignal != null) {
        found = node;
        return;
      }
      node.visitChildren(visit);
    }

    final RenderBox? child = this.child;
    if (child != null) {
      visit(child);
    }
    _cachedSignalListener = found;
    return found;
  }

  @override
  bool hitTest(BoxHitTestResult result, {required Offset position}) {
    if (!size.contains(position)) {
      return false;
    }
    final RenderBox? child = this.child;
    if (child == null) {
      result.add(BoxHitTestEntry(this, position));
      return true;
    }
    final _LenisHitTestResult proxy = _LenisHitTestResult(
      result,
      this,
      position,
    );
    final bool hit = child.hitTest(proxy, position: position);
    if (hit && !proxy.inserted) {
      result.add(BoxHitTestEntry(this, position));
    }
    return hit || behavior == HitTestBehavior.opaque;
  }
}
