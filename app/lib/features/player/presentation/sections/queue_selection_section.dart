/// The Up next pane's multi-select bar (WP5.4, UX_SPEC §4.6).
///
/// Shows the selection count with Remove (the selected rows leave via the
/// catalogue's undoable remove) and Clear-selection actions.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Contextual bar shown while queue rows are selected.
class QueueSelectionSection extends StatelessWidget {
  const QueueSelectionSection({
    required this.selectedCount,
    required this.onRemoveSelected,
    required this.onClearSelection,
    super.key,
  });

  final int selectedCount;
  final VoidCallback onRemoveSelected;
  final VoidCallback onClearSelection;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Material(
      color: Theme.of(context).colorScheme.secondaryContainer,
      child: Row(
        children: <Widget>[
          const SizedBox(width: 12),
          Expanded(child: Text(l10n.queueSelectedCount(selectedCount))),
          TextButton.icon(
            onPressed: onRemoveSelected,
            icon: const Icon(AzuroseIcons.close),
            label: Text(l10n.queueRemoveSelected),
          ),
          IconButton(
            icon: const Icon(AzuroseIcons.close),
            tooltip: l10n.queueClearSelection,
            onPressed: onClearSelection,
          ),
        ],
      ),
    );
  }
}
