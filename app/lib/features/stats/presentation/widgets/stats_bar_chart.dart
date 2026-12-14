/// The Stats bar chart (WP5.7): a `CustomPainter` over Rust-aggregated values, in the
/// spirit of the PEQ response graph (`features/settings`) — scheme roles and text styles
/// only (§3.6), wrapped in a `RepaintBoundary` (§7.3) with a `Semantics` summary, because
/// a canvas carries no accessible values on its own.
///
/// No chart package (§7.3 rule 1): bars, gridline and tick labels are the whole drawing.
library;

import 'dart:math' as math;

import 'package:flutter/foundation.dart' show listEquals;
import 'package:material_ui/material_ui.dart';

/// One bar chart: [values] are listening milliseconds, [tickLabels] the label under each
/// bar (empty strings are skipped by the label stepping).
class StatsBarChart extends StatelessWidget {
  const StatsBarChart({
    required this.values,
    required this.tickLabels,
    required this.semanticsLabel,
    this.height = 150,
    super.key,
  });

  final List<int> values;
  final List<String> tickLabels;

  /// The accessible summary (peak value and its bar), from the ARB chart labels.
  final String semanticsLabel;

  final double height;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Semantics(
      label: semanticsLabel,
      child: RepaintBoundary(
        child: SizedBox(
          height: height,
          width: double.infinity,
          child: CustomPaint(
            painter: _BarChartPainter(
              values: values,
              tickLabels: tickLabels,
              barColor: scheme.primary,
              axisColor: scheme.outlineVariant,
              labelStyle: Theme.of(context).textTheme.bodySmall!
                  .copyWith(color: scheme.onSurfaceVariant),
            ),
          ),
        ),
      ),
    );
  }
}

class _BarChartPainter extends CustomPainter {
  _BarChartPainter({
    required this.values,
    required this.tickLabels,
    required this.barColor,
    required this.axisColor,
    required this.labelStyle,
  });

  final List<int> values;
  final List<String> tickLabels;
  final Color barColor;
  final Color axisColor;
  final TextStyle labelStyle;

  static const double _bottomPad = 18;
  static const double _topPad = 6;
  static const double _maxBarWidth = 36;

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty || values.isEmpty) {
      return;
    }
    final Rect plot = Rect.fromLTRB(
      0,
      _topPad,
      size.width,
      size.height - _bottomPad,
    );
    if (plot.width <= 0 || plot.height < 0) {
      return;
    }
    int peak = 0;
    for (final int value in values) {
      peak = math.max(peak, value);
    }

    // Baseline.
    canvas.drawLine(
      Offset(plot.left, plot.bottom),
      Offset(plot.right, plot.bottom),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1
        ..color = axisColor,
    );

    final double slot = plot.width / values.length;
    // Keep bar width like 1.0: a fraction of the slot, capped so sparse charts
    // (7 weekdays, one lifetime year) never become solid slabs.
    final double barWidth = (slot * (slot > 14 ? 0.62 : 0.74)).clamp(
      1.0,
      _maxBarWidth,
    );
    final Paint barPaint = Paint()..color = barColor;

    for (int i = 0; i < values.length; i++) {
      final double barHeight = peak == 0 ? 0 : plot.height * values[i] / peak;
      if (barHeight > 0) {
        final double x = plot.left + slot * i + (slot - barWidth) / 2;
        final Rect bar = Rect.fromLTWH(
          x,
          plot.bottom - barHeight,
          barWidth,
          barHeight,
        );
        final double radius = math.min(4.0, barWidth / 2);
        canvas.drawRRect(
          RRect.fromRectAndCorners(
            bar,
            topLeft: Radius.circular(radius),
            topRight: Radius.circular(radius),
          ),
          barPaint,
        );
      }
    }

    // Tick labels: the caller thins them (period grain rules); draw every non-empty one.
    for (int i = 0; i < values.length; i++) {
      final String label = i < tickLabels.length ? tickLabels[i] : '';
      if (label.isEmpty) {
        continue;
      }
      final TextPainter painter = TextPainter(
        text: TextSpan(text: label, style: labelStyle),
        textDirection: TextDirection.ltr,
      )..layout(maxWidth: 96);
      final double x = plot.left + slot * i + slot / 2 - painter.width / 2;
      painter.paint(
        canvas,
        Offset(
          x.clamp(0, math.max(0, size.width - painter.width)),
          plot.bottom + 3,
        ),
      );
      painter.dispose();
    }
  }

  @override
  bool shouldRepaint(_BarChartPainter oldDelegate) =>
      !listEquals(values, oldDelegate.values) ||
      !listEquals(tickLabels, oldDelegate.tickLabels) ||
      barColor != oldDelegate.barColor ||
      axisColor != oldDelegate.axisColor ||
      labelStyle != oldDelegate.labelStyle;
}
