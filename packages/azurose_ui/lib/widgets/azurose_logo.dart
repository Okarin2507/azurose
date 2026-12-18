import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show ColorScheme, Theme;

/// The two-tone Azurose mark (`packaging/linux/icons/azurose-bare.svg`),
/// cropped to `viewBox="86 86 340 340"` and tinted with Material 3 theme
/// colors (`colorScheme.primary` for the upper wave, `colorScheme.tertiary`
/// for the lower wave).
class AzuroseLogo extends StatelessWidget {
  const AzuroseLogo({this.size = 24, super.key});

  /// Square width and height in logical pixels.
  final double size;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return SizedBox(
      width: size,
      height: size,
      child: CustomPaint(
        painter: _AzuroseLogoPainter(
          topColor: scheme.primary,
          bottomColor: scheme.tertiary,
        ),
      ),
    );
  }
}

class _AzuroseLogoPainter extends CustomPainter {
  const _AzuroseLogoPainter({
    required this.topColor,
    required this.bottomColor,
  });

  final Color topColor;
  final Color bottomColor;

  // Source geometry from `packaging/linux/icons/azurose-bare.svg`, cropped to
  // `viewBox="86 86 340 340"`.
  static const double _vbOffset = 86;
  static const double _vbSize = 340;

  @override
  void paint(Canvas canvas, Size size) {
    final double scale = size.shortestSide / _vbSize;
    canvas.save();
    canvas.scale(scale, scale);
    canvas.translate(-_vbOffset, -_vbOffset);

    final Path aPath = Path()
      ..moveTo(146, 386)
      ..lineTo(256, 138)
      ..lineTo(366, 386);

    final Path topClip = Path()
      ..moveTo(90, 300)
      ..cubicTo(156, 268, 204, 268, 256, 300)
      ..cubicTo(308, 332, 356, 332, 422, 300)
      ..lineTo(422, 40)
      ..lineTo(90, 40)
      ..close();

    final Path bottomClip = Path()
      ..moveTo(90, 300)
      ..cubicTo(156, 268, 204, 268, 256, 300)
      ..cubicTo(308, 332, 356, 332, 422, 300)
      ..lineTo(422, 470)
      ..lineTo(90, 470)
      ..close();

    final Path waveCut = Path()
      ..moveTo(90, 300)
      ..cubicTo(156, 268, 204, 268, 256, 300)
      ..cubicTo(308, 332, 356, 332, 422, 300);

    final Paint strokePaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 78
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round
      ..isAntiAlias = true;

    canvas.saveLayer(const Rect.fromLTWH(0, 0, 512, 512), Paint());

    canvas.save();
    canvas.clipPath(topClip);
    canvas.drawPath(aPath, strokePaint..color = topColor);
    canvas.restore();

    canvas.save();
    canvas.clipPath(bottomClip);
    canvas.drawPath(aPath, strokePaint..color = bottomColor);
    canvas.restore();

    final Paint cutPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 18
      ..strokeCap = StrokeCap.round
      ..blendMode = BlendMode.clear
      ..isAntiAlias = true;
    canvas.drawPath(waveCut, cutPaint);

    canvas.restore();
    canvas.restore();
  }

  @override
  bool shouldRepaint(_AzuroseLogoPainter oldDelegate) =>
      oldDelegate.topColor != topColor ||
      oldDelegate.bottomColor != bottomColor;
}
