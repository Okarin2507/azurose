/// Lenis-style smooth scrolling for desktop lists (legacy iced `smooth_scroll.rs`).
///
/// Mouse-wheel notches extend a damped glide driven by a continuous
/// [LenisScrollActivity] through `ScrollActivityDelegate.setPixels`, so one
/// glide emits a single `ScrollStart`/`ScrollEnd` pair and the scrollbar is
/// never reset per frame. Trackpad pixel deltas move 1:1 inside a lightweight
/// [LenisTrackpadActivity] and coast kinetically after the fingers lift. A
/// [Ticker] exists only while a wheel glide runs; modified wheels, pan/zoom,
/// reduced motion and non-desktop platforms stay on the native path.
/// [ScrollGlideScope] reports active scrolling/gliding.
library;

import 'package:azurose_ui/scroll/lenis_pointer_region.dart';
import 'package:azurose_ui/scroll/lenis_scroll_activity.dart';
import 'package:azurose_ui/scroll/lenis_scroll_driver.dart';
import 'package:azurose_ui/scroll/lenis_scroll_physics.dart';
import 'package:azurose_ui/scroll/scroll_glide_scope.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

export 'package:azurose_ui/scroll/lenis_math.dart';
export 'package:azurose_ui/scroll/lenis_scroll_activity.dart'
    show LenisScrollActivity, LenisTrackpadActivity;
export 'package:azurose_ui/scroll/lenis_scroll_physics.dart'
    show
        LenisBallisticSimulation,
        LenisDesktopScrollPhysics,
        LenisTouchScrollPhysics;
export 'package:azurose_ui/scroll/scroll_glide_scope.dart'
    show ScrollGlideScope;

/// Smooth wheel and touchpad scrolling for one vertical scrollable on desktop.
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
    with TickerProviderStateMixin {
  late final LenisScrollDriver _driver;
  bool _disableAnimations = false;

  @override
  void initState() {
    super.initState();
    _driver = LenisScrollDriver(
      vsync: this,
      axisDirection: () => widget.axisDirection,
      isAnimationsDisabled: () => !mounted || _disableAnimations,
      isActive: () => mounted,
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _disableAnimations = MediaQuery.disableAnimationsOf(context);
  }

  /// Resolves this scrollable's own position.
  ///
  /// [AzuroseScrollBehavior.buildScrollbar] runs inside `ScrollableState.build`,
  /// so this state's context is a descendant of that exact [ScrollableState]
  /// even when the scroll view has no explicit controller or shares a
  /// multi-client [PrimaryScrollController]. A standalone [LenisSmoothScroll]
  /// with no matching ancestor falls back to [widget.controller].
  ScrollPosition? _resolvePosition() {
    final ScrollableState? own = context
        .findAncestorStateOfType<ScrollableState>();
    final ScrollController? controller = widget.controller;
    if (own != null &&
        axisDirectionToAxis(own.widget.axisDirection) ==
            axisDirectionToAxis(widget.axisDirection)) {
      final ScrollPosition position = own.position;
      if (controller == null || controller.positions.contains(position)) {
        return position;
      }
    }
    if (controller != null &&
        controller.hasClients &&
        controller.positions.length == 1) {
      return controller.position;
    }
    return null;
  }

  void _handlePointerSignal(PointerSignalEvent event) {
    if (!mounted) {
      return;
    }
    if (event is PointerScrollInertiaCancelEvent) {
      _driver.cancelAll();
      return;
    }
    if (event is! PointerScrollEvent) {
      return;
    }
    if (_disableAnimations) {
      return;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    if (keyboard.isShiftPressed ||
        keyboard.isControlPressed ||
        keyboard.isAltPressed ||
        keyboard.isMetaPressed) {
      return;
    }
    _driver.handlePointerSignal(event, _resolvePosition());
  }

  @override
  void dispose() {
    _driver.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ScrollGlideTracker(
      external: _driver.gliding,
      child: LenisPointerRegion(
        onPointerSignal: _handlePointerSignal,
        onPointerDown: (PointerDownEvent _) => _driver.cancelAll(),
        onPointerPanZoomStart: (PointerPanZoomStartEvent _) =>
            _driver.cancelAll(),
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
  ScrollPhysics getScrollPhysics(BuildContext context) {
    final ScrollPhysics base = super.getScrollPhysics(context);
    final TargetPlatform platform = Theme.of(context).platform;
    if (_isDesktop(platform)) {
      return LenisDesktopScrollPhysics(parent: base);
    }
    if (platform == TargetPlatform.android ||
        platform == TargetPlatform.fuchsia) {
      return LenisTouchScrollPhysics(parent: base);
    }
    return base;
  }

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
