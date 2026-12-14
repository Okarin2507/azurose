/// The full player's large cover (WP5.3, UX_SPEC §4.7).
///
/// Tonal surface, no blur (§3.6, §7.3): the cover fills an official
/// `MaterialShapes.square` clip (through `Material`'s shape, `azurose_ui`'s
/// shape catalogue) and `CoverImage` decodes it at the size actually shown.
/// On Compact a horizontal swipe changes track and a swipe down asks the
/// caller to close (§4.7); wide layouts pass no swipe callbacks.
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

  final VoidCallback? onSwipePrevious;
  final VoidCallback? onSwipeNext;
  final VoidCallback? onSwipeDown;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final bool swipable =
        onSwipeNext != null || onSwipePrevious != null || onSwipeDown != null;
    final Widget cover = Semantics(
      label: coverSemanticLabel,
      hint: swipable ? l10n.playerCoverSwipeHint : null,
      child: Material(
        shape: MaterialShapeBorder(shape: MaterialShapes.square),
        clipBehavior: Clip.antiAlias,
        child: CoverImage(
          path: coverPath,
          letter: coverLetter,
          semanticLabel: coverSemanticLabel,
        ),
      ),
    );
    final Widget sized = extent == null
        ? cover
        : SizedBox.square(dimension: extent, child: cover);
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
