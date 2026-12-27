/// Progress indicator wrappers that honour `MediaQuery.disableAnimations` and
/// isolate repaints behind a [RepaintBoundary] (§7.3).
///
/// Official Material [LinearProgressIndicator] and [CircularProgressIndicator]
/// spin continuously while indeterminate even when animations are disabled or
/// the app is hidden/backgrounded. When animations are off and [value] is null,
/// these wrappers render a static determinate fraction instead of running a
/// ticker.
library;

import 'dart:ui' show SemanticsRole;

import 'package:material_ui/material_ui.dart';

/// Indeterminate-safe [LinearProgressIndicator] wrapped in a [RepaintBoundary].
class AzuroseLinearProgress extends StatelessWidget {
  const AzuroseLinearProgress({
    this.value,
    this.backgroundColor,
    this.color,
    this.minHeight,
    this.borderRadius,
    this.semanticsLabel,
    this.semanticsValue,
    super.key,
  });

  final double? value;
  final Color? backgroundColor;
  final Color? color;
  final double? minHeight;
  final BorderRadiusGeometry? borderRadius;
  final String? semanticsLabel;
  final String? semanticsValue;

  @override
  Widget build(BuildContext context) {
    final bool staticFallback =
        value == null && MediaQuery.disableAnimationsOf(context);
    final Widget indicator = LinearProgressIndicator(
      value: staticFallback ? 0.35 : value,
      backgroundColor: backgroundColor,
      color: color,
      minHeight: minHeight,
      borderRadius: borderRadius,
      semanticsLabel: semanticsLabel,
      semanticsValue: semanticsValue,
    );
    return RepaintBoundary(
      child: staticFallback
          ? Semantics(
              role: SemanticsRole.loadingSpinner,
              label: semanticsLabel,
              value: semanticsValue,
              excludeSemantics: true,
              child: indicator,
            )
          : indicator,
    );
  }
}

/// Indeterminate-safe [CircularProgressIndicator] wrapped in a [RepaintBoundary].
class AzuroseCircularProgress extends StatelessWidget {
  const AzuroseCircularProgress({
    this.value,
    this.backgroundColor,
    this.color,
    this.strokeWidth,
    this.semanticsLabel,
    this.semanticsValue,
    super.key,
  });

  final double? value;
  final Color? backgroundColor;
  final Color? color;
  final double? strokeWidth;
  final String? semanticsLabel;
  final String? semanticsValue;

  @override
  Widget build(BuildContext context) {
    final bool staticFallback =
        value == null && MediaQuery.disableAnimationsOf(context);
    final Widget indicator = CircularProgressIndicator(
      value: staticFallback ? 0.7 : value,
      backgroundColor: backgroundColor,
      color: color,
      strokeWidth: strokeWidth,
      semanticsLabel: semanticsLabel,
      semanticsValue: semanticsValue,
    );
    return RepaintBoundary(
      child: staticFallback
          ? Semantics(
              role: SemanticsRole.loadingSpinner,
              label: semanticsLabel,
              value: semanticsValue,
              excludeSemantics: true,
              child: indicator,
            )
          : indicator,
    );
  }
}
