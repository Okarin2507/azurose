/// The wide full player's immersive backdrop (WP5.19b).
///
/// Feature-private: the wide layout imports it directly; it is not part
/// of the player barrel. Split out of `full_player_wide_layout.dart`
/// (WP5.19b r1, §3.8 file-size rule) so the layout file stays well
/// under the 300-line soft limit.
///
/// With a resolved cover and animations on: the cover blurred at
/// sigma 28 under a 0.56-alpha black scrim, painted once behind a
/// `RepaintBoundary` so position ticks and tab switches never repaint
/// the blur. Otherwise (no cover, reduced motion, animations off in
/// settings or by the power tier — the app folds all of those into
/// `MediaQuery.disableAnimations`, which the layout checks): a tonal
/// radial gradient from the scheme's `primaryContainer` to its surface.
library;

import 'dart:ui' show ImageFilter;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

/// The blurred-cover-under-scrim backdrop, or the tonal gradient.
class FullPlayerBackdrop extends StatelessWidget {
  const FullPlayerBackdrop({
    required this.coverPath,
    required this.track,
    required this.blurBackdrop,
    super.key,
  });

  /// The resolved cover cache path; only read when [blurBackdrop].
  final String? coverPath;

  /// Only the album letter feeds the placeholder tile behind the blur.
  final Track? track;

  /// True when a cover exists and animations are on (the layout owns
  /// that gate, WP5.19b).
  final bool blurBackdrop;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    if (!blurBackdrop) {
      final Color topTint = Color.alphaBlend(
        scheme.primaryContainer.withValues(alpha: 0.45),
        scheme.surface,
      );
      return DecoratedBox(
        decoration: BoxDecoration(
          gradient: RadialGradient(
            center: const Alignment(0.0, -0.75),
            radius: 1.35,
            colors: <Color>[topTint, scheme.surface],
          ),
        ),
      );
    }
    return RepaintBoundary(
      child: Stack(
        fit: StackFit.expand,
        children: <Widget>[
          ImageFiltered(
            imageFilter: ImageFilter.blur(sigmaX: 28, sigmaY: 28),
            child: CoverImage(path: coverPath, letter: track?.album),
          ),
          DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                stops: const <double>[0.0, 0.48, 1.0],
                colors: <Color>[
                  Colors.black.withValues(alpha: 0.54),
                  Colors.black.withValues(alpha: 0.64),
                  Colors.black.withValues(alpha: 0.76),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
