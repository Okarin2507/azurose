/// The contextual selection bar (UX_SPEC §4.2): shown in place of the toolbar
/// rows as soon as one item is selected.
///
/// Dumb: the count and every action arrive as parameters. The overflow
/// [menu] is built by the caller from `core/actions` (`SelectionActions`), so
/// the bar never invents its own entries.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// "[x] N selected   [Play] [Play next] [Add to queue] (⋮) (x)".
class SelectionBar extends StatelessWidget {
  const SelectionBar({
    required this.count,
    required this.onClear,
    this.onPlay,
    this.onPlayNext,
    this.onAddToQueue,
    this.menu,
    super.key,
  });

  final int count;
  final VoidCallback onClear;
  final VoidCallback? onPlay;
  final VoidCallback? onPlayNext;
  final VoidCallback? onAddToQueue;

  /// The catalogue overflow (`SelectionActions.menu`), when it has entries.
  final Widget? menu;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainerHighest,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 8, 8, 8),
        child: Wrap(
          spacing: 8,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            Text(l10n.librarySelectedCount(count)),
            if (onPlay != null)
              FilledButton.icon(
                onPressed: onPlay,
                icon: const Icon(AzuroseIcons.playArrow),
                label: Text(l10n.playerPlay),
              ),
            if (onPlayNext != null)
              FilledButton.tonalIcon(
                onPressed: onPlayNext,
                icon: const Icon(AzuroseIcons.skipNext),
                label: Text(l10n.actionPlayNext),
              ),
            if (onAddToQueue != null)
              FilledButton.tonalIcon(
                onPressed: onAddToQueue,
                icon: const Icon(AzuroseIcons.queueMusic),
                label: Text(l10n.actionAddToQueue),
              ),
            ?menu,
            IconButton(
              icon: const Icon(AzuroseIcons.close),
              tooltip: l10n.libraryClearSelection,
              onPressed: onClear,
            ),
          ],
        ),
      ),
    );
  }
}
