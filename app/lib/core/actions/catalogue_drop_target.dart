/// A drop target for [CatalogueDrag] payloads (WP5.14, UX_SPEC §5.4).
///
/// One wrapper serves the playlist rows and the queue pane: it accepts the
/// payload through `onWillAcceptWithDetails` (a target that rejects, such as a
/// smart playlist, never highlights or fires), highlights itself with the
/// theme's `secondaryContainer` while a valid drag hovers, and hands the
/// payload to [onAccept] on drop.
library;

import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:material_ui/material_ui.dart';

/// Accepts or rejects one [CatalogueDrag] over [child].
class CatalogueDropTarget extends StatelessWidget {
  const CatalogueDropTarget({
    required this.onAccept,
    required this.child,
    this.accepts = true,
    super.key,
  });

  /// Called on drop with the accepted payload.
  final ValueChanged<CatalogueDrag> onAccept;

  /// False marks a visible target that must refuse every drag (a smart
  /// playlist); the rejection is explicit, not a missing target.
  final bool accepts;

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return DragTarget<CatalogueDrag>(
      onWillAcceptWithDetails: (DragTargetDetails<CatalogueDrag> details) =>
          accepts &&
          (details.data.isAlbum || details.data.trackKeys.isNotEmpty),
      onAcceptWithDetails: (DragTargetDetails<CatalogueDrag> details) =>
          onAccept(details.data),
      builder:
          (
            BuildContext context,
            List<CatalogueDrag?> candidates,
            List<Object?> rejected,
          ) {
            if (!accepts || candidates.isEmpty) {
              return child;
            }
            // A `Material` (not a plain coloured box) so a `ListTile` inside
            // still paints its ink on the highlight.
            return Material(
              color: Theme.of(context).colorScheme.secondaryContainer,
              child: child,
            );
          },
    );
  }
}
