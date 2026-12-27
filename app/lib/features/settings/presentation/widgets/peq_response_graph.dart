/// The PEQ response graph (UX_SPEC §4.8): a `CustomPainter` over the curve points Rust
/// computed, wrapped in a `RepaintBoundary` (§7.3). The bold line is the profile's combined
/// response; the dashed line is the 0 dB target. Frequencies are log-spaced (20 Hz..20 kHz),
/// gains in decibels; only scheme colour roles and text styles are used (§3.6 custom widgets).
library;

import 'dart:math' as math;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

/// The response graph surface.
class PeqResponseGraph extends StatelessWidget {
  const PeqResponseGraph({required this.curve, this.height = 176, super.key});

  /// The Rust curve points (log-spaced frequency, gain in decibels).
  final List<PeqCurvePoint> curve;

  final double height;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Semantics(
      label: l10n.settingsPeqGraphLabel,
      child: Container(
        color: scheme.surfaceContainer,
        child: RepaintBoundary(
          child: SizedBox(
            height: height,
            width: double.infinity,
            child: CustomPaint(
              painter: _PeqResponsePainter(
                curve: curve,
                curveColor: scheme.primary,
                gridColor: scheme.outlineVariant,
                targetColor: scheme.onSurfaceVariant,
                labelStyle: Theme.of(context).textTheme.bodySmall!
                    .copyWith(color: scheme.onSurfaceVariant),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _PeqResponsePainter extends CustomPainter {
  _PeqResponsePainter({
    required this.curve,
    required this.curveColor,
    required this.gridColor,
    required this.targetColor,
    required this.labelStyle,
  });

  final List<PeqCurvePoint> curve;
  final Color curveColor;
  final Color gridColor;
  final Color targetColor;
  final TextStyle labelStyle;

  static const double _minHz = 20;
  static const double _maxHz = 20000;
  static const List<double> _gridFreqs = <double>[
    20,
    50,
    100,
    200,
    500,
    1000,
    2000,
    5000,
    10000,
    20000,
  ];
  static const List<(double, String)> _freqLabels = <(double, String)>[
    (20, '20'),
    (100, '100'),
    (1000, '1k'),
    (10000, '10k'),
    (20000, '20k'),
  ];

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) {
      return;
    }
    const double leftPad = 36;
    const double rightPad = 10;
    const double topPad = 10;
    const double bottomPad = 20;
    final Rect plot = Rect.fromLTRB(
      leftPad,
      topPad,
      size.width - rightPad,
      size.height - bottomPad,
    );
    if (plot.width <= 0 || plot.height <= 0) {
      return;
    }

    double minDb = 0;
    double maxDb = 0;
    for (final PeqCurvePoint point in curve) {
      minDb = math.min(minDb, point.db);
      maxDb = math.max(maxDb, point.db);
    }
    double lo = math.max(-24.0, math.min(0.0, minDb) - 1.5);
    double hi = math.min(24.0, math.max(0.0, maxDb) + 1.5);
    final double shortfall = 12 - (hi - lo);
    if (shortfall > 0) {
      // Compute both edges from the same half-padding first, so a flat 0 dB curve
      // expands symmetrically to -6..+6 instead of drifting upward.
      final double halfPad = shortfall / 2;
      lo = math.max(-24.0, lo - halfPad);
      hi = math.min(24.0, hi + halfPad);
    }

    double xFor(double freqHz) =>
        plot.left +
        (math.log(freqHz) - math.log(_minHz)) /
            (math.log(_maxHz) - math.log(_minHz)) *
            plot.width;
    double yFor(double db) => plot.top + (hi - db) / (hi - lo) * plot.height;

    final Paint gridPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..color = gridColor;

    for (final double freq in _gridFreqs) {
      final double x = xFor(freq);
      canvas.drawLine(Offset(x, plot.top), Offset(x, plot.bottom), gridPaint);
    }
    for (final double db in <double>[-12, -6, 0, 6, 12]) {
      if (db < lo || db > hi) {
        continue;
      }
      final double y = yFor(db);
      canvas.drawLine(Offset(plot.left, y), Offset(plot.right, y), gridPaint);
      _drawLabel(
        canvas,
        '${db.toInt()}',
        Offset(plot.left - 6, y),
        alignEnd: true,
      );
    }

    // The 0 dB target, dashed.
    final double zeroY = yFor(0);
    final Paint targetPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.2
      ..color = targetColor;
    double dashX = plot.left;
    while (dashX < plot.right) {
      final double dashEnd = math.min(plot.right, dashX + 6);
      canvas.drawLine(
        Offset(dashX, zeroY),
        Offset(dashEnd, zeroY),
        targetPaint,
      );
      dashX = dashEnd + 4;
    }

    // The combined response.
    if (curve.length > 1) {
      final Path path = Path();
      for (int i = 0; i < curve.length; i++) {
        final PeqCurvePoint point = curve[i];
        final double x = xFor(point.freqHz.clamp(_minHz, _maxHz));
        final double y = yFor(point.db.clamp(lo, hi));
        if (i == 0) {
          path.moveTo(x, y);
        } else {
          path.lineTo(x, y);
        }
      }
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.4
          ..strokeCap = StrokeCap.round
          ..strokeJoin = StrokeJoin.round
          ..color = curveColor,
      );
    }

    for (final (double freq, String label) in _freqLabels) {
      _drawLabel(
        canvas,
        label,
        Offset(xFor(freq), plot.bottom + 4),
        alignCenter: true,
      );
    }
  }

  void _drawLabel(
    Canvas canvas,
    String text,
    Offset anchor, {
    bool alignEnd = false,
    bool alignCenter = false,
  }) {
    final TextPainter painter = TextPainter(
      text: TextSpan(text: text, style: labelStyle),
      textDirection: TextDirection.ltr,
    )..layout(maxWidth: 60);
    final double dx = alignEnd
        ? anchor.dx - painter.width
        : alignCenter
        ? anchor.dx - painter.width / 2
        : anchor.dx;
    final double dy = alignEnd ? anchor.dy - painter.height / 2 : anchor.dy;
    painter.paint(canvas, Offset(dx, dy));
    painter.dispose();
  }

  @override
  bool shouldRepaint(_PeqResponsePainter oldDelegate) =>
      !identical(curve, oldDelegate.curve) ||
      curveColor != oldDelegate.curveColor ||
      gridColor != oldDelegate.gridColor ||
      targetColor != oldDelegate.targetColor ||
      labelStyle != oldDelegate.labelStyle;
}
