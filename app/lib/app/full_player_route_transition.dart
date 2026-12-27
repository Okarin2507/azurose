/// Vertical bottom-up route transition for the mobile Full Player route.
///
/// Covers non-desktop hosts (compact phones and tablets below 840 dp). Mirrors
/// the bottom mini-player anchor while snapping instantly when
/// `MediaQuery.disableAnimations` is true. Manages its own [CurvedAnimation]
/// so repeated rebuilds never leak animation listeners.
library;

import 'package:flutter/widgets.dart';
import 'package:go_router/go_router.dart';

/// Builds a bottom-up slide [CustomTransitionPage] for the compact Full Player.
Page<void> fullPlayerMobilePage(
  BuildContext context,
  GoRouterState state,
  Widget child,
) {
  final bool disabled = MediaQuery.disableAnimationsOf(context);
  return CustomTransitionPage<void>(
    key: state.pageKey,
    name: state.name ?? state.path,
    restorationId: state.pageKey.value,
    opaque: false,
    transitionDuration: disabled
        ? Duration.zero
        : const Duration(milliseconds: 300),
    reverseTransitionDuration: disabled
        ? Duration.zero
        : const Duration(milliseconds: 220),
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

  CurvedAnimation? _curved;
  Animation<Offset>? _position;

  void _rebuildCurve() {
    if (_curved != null && identical(_curved!.parent, widget.animation)) {
      return;
    }
    _curved?.dispose();
    final CurvedAnimation curved = CurvedAnimation(
      parent: widget.animation,
      curve: Curves.easeOutCubic,
      reverseCurve: Curves.easeInCubic,
    );
    _curved = curved;
    _position = _slideTween.animate(curved);
  }

  @override
  void initState() {
    super.initState();
    _rebuildCurve();
  }

  @override
  void didUpdateWidget(covariant _FullPlayerSlideTransition oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.animation, widget.animation)) {
      _rebuildCurve();
    }
  }

  @override
  void dispose() {
    _curved?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final Animation<Offset> position = _position!;
    return SlideTransition(position: position, child: widget.child);
  }
}
