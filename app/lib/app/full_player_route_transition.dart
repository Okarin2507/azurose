/// Vertical bottom-up route transition for the mobile Full Player route.
///
/// Covers non-desktop hosts (compact phones and tablets below 840 dp). Mirrors
/// the bottom mini-player anchor with expressive deceleration and a gentle
/// fade-in while snapping instantly when `MediaQuery.disableAnimations` is
/// true. Manages its own [CurvedAnimation]s so repeated rebuilds never leak
/// animation listeners.
library;

import 'package:azurose_ui/theme/motion.dart';
import 'package:flutter/widgets.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' show Theme;

/// Builds a bottom-up slide [CustomTransitionPage] for the compact Full Player.
Page<void> fullPlayerMobilePage(
  BuildContext context,
  GoRouterState state,
  Widget child,
) {
  final bool disabled = MediaQuery.disableAnimationsOf(context);
  final AzuroseMotion motion =
      Theme.of(context).extension<AzuroseMotion>() ?? AzuroseMotion.expressive;
  return CustomTransitionPage<void>(
    key: state.pageKey,
    name: state.name ?? state.path,
    restorationId: state.pageKey.value,
    opaque: false,
    transitionDuration: disabled ? Duration.zero : motion.emphasizedDuration,
    reverseTransitionDuration: disabled ? Duration.zero : motion.mediumDuration,
    transitionsBuilder:
        (
          BuildContext context,
          Animation<double> animation,
          Animation<double> secondaryAnimation,
          Widget child,
        ) {
          if (disabled || MediaQuery.disableAnimationsOf(context)) {
            return child;
          }
          return _FullPlayerSlideTransition(animation: animation, child: child);
        },
    child: child,
  );
}

class _FullPlayerSlideTransition extends StatefulWidget {
  const _FullPlayerSlideTransition({
    required this.animation,
    required this.child,
  });

  final Animation<double> animation;
  final Widget child;

  @override
  State<_FullPlayerSlideTransition> createState() =>
      _FullPlayerSlideTransitionState();
}

class _FullPlayerSlideTransitionState
    extends State<_FullPlayerSlideTransition> {
  static final Tween<Offset> _slideTween = Tween<Offset>(
    begin: const Offset(0, 1),
    end: Offset.zero,
  );

  CurvedAnimation? _slideCurve;
  CurvedAnimation? _fadeCurve;
  Animation<Offset>? _position;

  void _rebuildCurve(BuildContext context) {
    if (_slideCurve != null &&
        _fadeCurve != null &&
        identical(_slideCurve!.parent, widget.animation)) {
      return;
    }
    _slideCurve?.dispose();
    _fadeCurve?.dispose();
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    final CurvedAnimation slide = CurvedAnimation(
      parent: widget.animation,
      curve: motion.emphasizedDecelerate,
      reverseCurve: motion.emphasizedAccelerate,
    );
    final CurvedAnimation fade = CurvedAnimation(
      parent: widget.animation,
      curve: Interval(0.0, 0.35, curve: motion.standardCurve),
      reverseCurve: Interval(0.65, 1.0, curve: motion.standardCurve),
    );
    _slideCurve = slide;
    _fadeCurve = fade;
    _position = _slideTween.animate(slide);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _rebuildCurve(context);
  }

  @override
  void didUpdateWidget(covariant _FullPlayerSlideTransition oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.animation, widget.animation)) {
      _rebuildCurve(context);
    }
  }

  @override
  void dispose() {
    _slideCurve?.dispose();
    _fadeCurve?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return FadeTransition(
      opacity: _fadeCurve!,
      child: SlideTransition(position: _position!, child: widget.child),
    );
  }
}
