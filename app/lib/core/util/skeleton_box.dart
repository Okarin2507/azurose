/// A lightweight M3 skeleton placeholder (WP5.19a): a tonal block that gently
/// pulses while its page's first data loads, so switching top-level tabs
/// never flashes a blank or spinner-only body.
///
/// Wrap a group of [SkeletonBox] widgets in [SkeletonPulseScope] so every block
/// shares one [AnimationController] and one ticker, pulsing in lockstep.
/// Static when animations are disabled (`MediaQuery.disableAnimationsOf` —
/// the app forces that off in power-saver tiers and from the
/// `EnableAnimations` setting): no ticker runs. Tickers also stop
/// automatically while the route is hidden (`TickerMode`, §7.3). Colours and
/// shape come from the theme only (§3.6: scheme roles, no hard-coded
/// colours). Decorative: excluded from semantics.
library;

import 'package:material_ui/material_ui.dart';

const Duration _kPulseDuration = Duration(milliseconds: 1400);

/// Shares one pulse [AnimationController] with every descendant [SkeletonBox].
class SkeletonPulseScope extends StatefulWidget {
  const SkeletonPulseScope({required this.child, super.key});

  final Widget child;

  @override
  State<SkeletonPulseScope> createState() => _SkeletonPulseScopeState();
}

class _SkeletonPulseScopeState extends State<SkeletonPulseScope>
    with SingleTickerProviderStateMixin {
  late final AnimationController _pulse = AnimationController(
    vsync: this,
    duration: _kPulseDuration,
  );
  bool _pulsing = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    if (disabled) {
      if (_pulsing) {
        _pulse.stop();
        _pulsing = false;
      }
    } else if (!_pulsing) {
      _pulse.repeat(reverse: true);
      _pulsing = true;
    }
  }

  @override
  void dispose() {
    _pulse.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      _SkeletonPulseInherited(controller: _pulse, child: widget.child);
}

class _SkeletonPulseInherited extends InheritedWidget {
  const _SkeletonPulseInherited({
    required this.controller,
    required super.child,
  });

  final AnimationController controller;

  @override
  bool updateShouldNotify(_SkeletonPulseInherited oldWidget) =>
      controller != oldWidget.controller;

  static AnimationController? maybeOf(BuildContext context) => context
      .dependOnInheritedWidgetOfExactType<_SkeletonPulseInherited>()
      ?.controller;
}

/// One skeleton block: size it like the content it stands in for.
class SkeletonBox extends StatefulWidget {
  const SkeletonBox({
    this.width,
    this.height,
    this.borderRadius = const BorderRadius.all(Radius.circular(12)),
    super.key,
  });

  /// The block's width in dp, or null to stretch (in a stretched column).
  final double? width;

  /// The block's height in dp.
  final double? height;

  /// The corner radius; defaults to the 12 dp card corner the placeholder
  /// blocks stand in for.
  final BorderRadiusGeometry? borderRadius;

  @override
  State<SkeletonBox> createState() => _SkeletonBoxState();
}

class _SkeletonBoxState extends State<SkeletonBox>
    with SingleTickerProviderStateMixin {
  AnimationController? _localPulse;
  bool _localPulsing = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final AnimationController? shared = _SkeletonPulseInherited.maybeOf(
      context,
    );
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    if (shared != null || disabled) {
      if (_localPulse != null) {
        _localPulse!.dispose();
        _localPulse = null;
        _localPulsing = false;
      }
    } else {
      _localPulse ??= AnimationController(
        vsync: this,
        duration: _kPulseDuration,
      );
      if (!_localPulsing) {
        _localPulse!.repeat(reverse: true);
        _localPulsing = true;
      }
    }
  }

  @override
  void dispose() {
    _localPulse?.dispose();
    super.dispose();
  }

  Widget _box(Color color) {
    return Container(
      width: widget.width,
      height: widget.height,
      decoration: BoxDecoration(
        color: color,
        borderRadius: widget.borderRadius,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    final AnimationController? pulse =
        _SkeletonPulseInherited.maybeOf(context) ?? _localPulse;
    return ExcludeSemantics(
      child: RepaintBoundary(
        child: (disabled || pulse == null)
            ? _box(scheme.surfaceContainerHighest)
            : AnimatedBuilder(
                animation: pulse,
                builder: (BuildContext context, Widget? _) => _box(
                  Color.lerp(
                    scheme.surfaceContainerHighest,
                    scheme.surfaceContainerLow,
                    pulse.value,
                  )!,
                ),
              ),
      ),
    );
  }
}
