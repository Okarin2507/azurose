/// The full player's large cover (WP5.3, UX_SPEC §4.7).
///
/// The cover fills an official `MaterialShapes.square` clip (through
/// `Material`'s shape, `azurose_ui`'s shape catalogue) and `CoverImage`
/// decodes it at the size actually shown. On Compact a horizontal swipe
/// changes track and a swipe down asks the caller to close (§4.7); wide
/// layouts pass no swipe callbacks. WP5.19b: the wide one-block layout
/// asks for a 16 dp radius and a soft elevation shadow instead.
library;

import 'dart:async';

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The large cover with optional swipe gestures.
class FullPlayerCover extends ConsumerWidget {
  const FullPlayerCover({
    required this.coverPath,
    required this.coverLetter,
    required this.coverSemanticLabel,
    this.extent,
    this.cornerRadius,
    this.onSwipePrevious,
    this.onSwipeNext,
    this.onSwipeDown,
    super.key,
  });

  /// The cover cache path, or null for the placeholder tile.
  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;

  /// Square edge length; null lets the parent size the cover.
  final double? extent;

  /// Corner radius in dp; null keeps the `MaterialShapes.square` clip.
  final double? cornerRadius;

  final VoidCallback? onSwipePrevious;
  final VoidCallback? onSwipeNext;
  final VoidCallback? onSwipeDown;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool swipable =
        onSwipeNext != null || onSwipePrevious != null || onSwipeDown != null;
    final double? radius = cornerRadius;
    final Widget cover = Semantics(
      label: coverSemanticLabel,
      hint: swipable ? l10n.playerCoverSwipeHint : null,
      child: Material(
        shape: radius == null
            ? MaterialShapeBorder(shape: MaterialShapes.square)
            : RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(radius),
              ),
        clipBehavior: Clip.antiAlias,
        child: CoverImage(
          path: coverPath,
          letter: coverLetter,
          semanticLabel: coverSemanticLabel,
        ),
      ),
    );
    // The block lifts its cover with a soft scheme shadow (a plain
    // elevated Material paints a hard dark edge in the goldens).
    final Color shadowColor = Theme.of(context).colorScheme.shadow;
    final Widget lifted = radius == null
        ? cover
        : DecoratedBox(
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(radius),
              boxShadow: <BoxShadow>[
                BoxShadow(
                  color: shadowColor.withValues(alpha: 0.18),
                  blurRadius: 24,
                  offset: const Offset(0, 8),
                ),
              ],
            ),
            child: cover,
          );
    final Widget sized = extent == null
        ? lifted
        : SizedBox.square(dimension: extent, child: lifted);
    if (onSwipePrevious == null && onSwipeNext == null && onSwipeDown == null) {
      return sized;
    }
    return GestureDetector(
      onHorizontalDragEnd: (DragEndDetails details) {
        final double velocity = details.primaryVelocity ?? 0;
        if (velocity > 300) {
          (onSwipePrevious ?? () => controller.previous().ignore())();
        } else if (velocity < -300) {
          (onSwipeNext ?? () => controller.next().ignore())();
        }
      },
      onVerticalDragEnd: onSwipeDown == null
          ? null
          : (DragEndDetails details) {
              if ((details.primaryVelocity ?? 0) > 300) {
                onSwipeDown!();
              }
            },
      child: sized,
    );
  }
}
