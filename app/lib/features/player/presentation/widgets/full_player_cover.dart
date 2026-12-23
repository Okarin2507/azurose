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
    this.playing = true,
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

  /// Drives the subtle M3 Expressive breathing scale (1.0 playing, 0.94 paused).
  final bool playing;

  final VoidCallback? onSwipePrevious;
  final VoidCallback? onSwipeNext;
  final VoidCallback? onSwipeDown;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool disableAnimations = MediaQuery.disableAnimationsOf(context);
    final bool swipable =
        onSwipeNext != null || onSwipePrevious != null || onSwipeDown != null;
    final double? radius = cornerRadius;
    final Widget image = CoverImage(
      key: ValueKey<String>('${coverPath ?? ''}|${coverLetter ?? ''}'),
      path: coverPath,
      letter: coverLetter,
      semanticLabel: coverSemanticLabel,
    );
    final Widget animatedImage = disableAnimations
        ? image
        : AnimatedSwitcher(
            duration: Durations.medium2,
            switchInCurve: Curves.easeOutCubic,
            switchOutCurve: Curves.easeIn,
            transitionBuilder: (Widget child, Animation<double> animation) =>
                FadeTransition(
                  opacity: animation,
                  child: ScaleTransition(
                    scale: Tween<double>(begin: 0.96, end: 1).animate(animation),
                    child: child,
                  ),
                ),
            child: image,
          );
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
        child: animatedImage,
      ),
    );
    final Widget lifted = radius == null
        ? cover
        : ClipRRect(
            borderRadius: BorderRadius.circular(radius),
            child: cover,
          );
    final Widget scaled = disableAnimations
        ? lifted
        : AnimatedScale(
            scale: playing ? 1.0 : 0.94,
            duration: const Duration(milliseconds: 420),
            curve: Curves.easeOutBack,
            child: lifted,
          );
    final Widget sized = extent == null
        ? scaled
        : SizedBox.square(dimension: extent, child: scaled);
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
