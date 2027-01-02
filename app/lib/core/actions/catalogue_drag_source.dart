/// The desktop drag source for catalogue rows and cards (WP5.14, UX_SPEC
/// §5.4): an official [Draggable] with a lightweight Material feedback card.
///
/// Desktop only: on touch platforms the same rows keep scrolling and
/// long-press selection untouched, and P6 gives them its own gesture. The
/// tap, double-click, menu and Ctrl/Shift selection all stay on the child,
/// because [Draggable] only wins the gesture arena once the pointer moves.
library;

import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Wraps [child] in a [Draggable] that carries a [CatalogueDrag].
///
/// The feedback card names the drag (a title or "N tracks") and badges its
/// track count; progressive Material components only (§3.6).
class CatalogueDragSource extends ConsumerWidget {
  const CatalogueDragSource({
    required this.drag,
    required this.child,
    this.enabled = true,
    this.isDesktop,
    super.key,
  });

  final CatalogueDrag drag;
  final Widget child;

  /// A row the page cannot drag (a header, an empty placeholder).
  final bool enabled;

  /// Pre-resolved desktop flag; skips per-card `capabilitiesProvider` watches
  /// inside large scrolling grids/lists when provided by the parent section.
  final bool? isDesktop;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final bool desktop = isDesktop ?? ref.watch(capabilitiesProvider).isDesktop;
    if (!enabled || !desktop) {
      return child;
    }
    return Draggable<CatalogueDrag>(
      data: drag,
      feedback: _DragFeedback(drag: drag),
      childWhenDragging: Opacity(opacity: 0.4, child: child),
      child: child,
    );
  }
}

/// The Material drag feedback: an icon with the track-count badge, the title
/// and an optional subtitle.
class _DragFeedback extends StatelessWidget {
  const _DragFeedback({required this.drag});

  final CatalogueDrag drag;

  @override
  Widget build(BuildContext context) {
    final ThemeData theme = Theme.of(context);
    return Card(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 280),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Badge.count(
                count: drag.count,
                isLabelVisible: drag.count > 1,
                child: Icon(
                  drag.isAlbum ? AzuroseIcons.album : AzuroseIcons.musicNote,
                  color: theme.colorScheme.primary,
                ),
              ),
              const SizedBox(width: 12),
              Flexible(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      drag.title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: theme.textTheme.titleSmall,
                    ),
                    if (drag.subtitle != null)
                      Text(
                        drag.subtitle!,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: theme.textTheme.bodySmall,
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
