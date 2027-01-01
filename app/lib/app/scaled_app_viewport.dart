/// Layout-safe global interface scaling wrapper (`ui.appScale`).
///
/// Wraps `MaterialApp.router` so every route, overlay, dialog, context menu,
/// tooltip and snackbar scales uniformly together. At `1.0` it returns the
/// child without extra `FittedBox` / `MediaQuery` layers, while keeping a
/// stable [GlobalKey] on the child so crossing `1.0` (or the safe viewport
/// clamp boundary) reparents the element tree without unmounting or losing
/// scroll positions, focus, or open overlays.
library;

import 'dart:math' as math;

import 'package:azurose/core/state/app_scale.dart';
import 'package:flutter/widgets.dart';

/// Minimum logical viewport dimensions preserved when scaling up (> 100%)
/// so compact mobile screens and the 400×122 mini player never clip.
const double minScaledLogicalWidth = 320.0;
const double minScaledLogicalHeight = 240.0;

/// Computes the effective scale factor after enforcing safe minimum logical
/// dimensions on narrow/short windows.
double effectiveAppScaleForViewport({
  required double requestedScale,
  required Size viewportSize,
}) {
  double effective = normalizeAppScale(requestedScale);
  if (effective <= 1.0 || viewportSize.width <= 0 || viewportSize.height <= 0) {
    return effective;
  }
  final double maxWidthScale = viewportSize.width > minScaledLogicalWidth
      ? viewportSize.width / minScaledLogicalWidth
      : 1.0;
  final double maxHeightScale = viewportSize.height > minScaledLogicalHeight
      ? viewportSize.height / minScaledLogicalHeight
      : 1.0;
  final double safeMax = math.min(maxWidthScale, maxHeightScale);
  if (effective > safeMax) {
    effective = safeMax;
  }
  return effective;
}

/// Scales [child] uniformly by [scale] while keeping overlays, hit-testing,
/// responsive breakpoints, and child element state intact.
class ScaledAppViewport extends StatefulWidget {
  const ScaledAppViewport({
    required this.scale,
    required this.child,
    super.key,
  });

  final double scale;
  final Widget child;

  @override
  State<ScaledAppViewport> createState() => _ScaledAppViewportState();
}

class _ScaledAppViewportState extends State<ScaledAppViewport> {
  final GlobalKey _childKey = GlobalKey(debugLabel: 'scaled-app-child');

  static EdgeInsets _divideInsets(EdgeInsets insets, double factor) =>
      EdgeInsets.fromLTRB(
        insets.left / factor,
        insets.top / factor,
        insets.right / factor,
        insets.bottom / factor,
      );

  @override
  Widget build(BuildContext context) {
    final Widget keyedChild = KeyedSubtree(key: _childKey, child: widget.child);
    if ((widget.scale - defaultAppScale).abs() < 0.0001) {
      return keyedChild;
    }
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final MediaQueryData? raw = MediaQuery.maybeOf(context);
        final Size viewportSize =
            constraints.hasBoundedWidth && constraints.hasBoundedHeight
            ? Size(constraints.maxWidth, constraints.maxHeight)
            : (raw?.size ?? Size.zero);
        if (viewportSize.width <= 0 || viewportSize.height <= 0) {
          return keyedChild;
        }
        final double effective = effectiveAppScaleForViewport(
          requestedScale: widget.scale,
          viewportSize: viewportSize,
        );
        if ((effective - 1.0).abs() < 0.0001) {
          return keyedChild;
        }
        final Size scaledSize = Size(
          viewportSize.width / effective,
          viewportSize.height / effective,
        );
        final Widget content = raw == null
            ? keyedChild
            : MediaQuery(
                data: raw.copyWith(
                  size: scaledSize,
                  devicePixelRatio: raw.devicePixelRatio * effective,
                  padding: _divideInsets(raw.padding, effective),
                  viewPadding: _divideInsets(raw.viewPadding, effective),
                  viewInsets: _divideInsets(raw.viewInsets, effective),
                  systemGestureInsets: _divideInsets(
                    raw.systemGestureInsets,
                    effective,
                  ),
                ),
                child: keyedChild,
              );
        return FittedBox(
          fit: BoxFit.fill,
          alignment: Alignment.topLeft,
          child: SizedBox(
            width: scaledSize.width,
            height: scaledSize.height,
            child: content,
          ),
        );
      },
    );
  }
}
