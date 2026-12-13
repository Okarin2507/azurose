/// One search result group (UX_SPEC §4.5): its heading with the hit count,
/// an optional "Show all N" expansion, the rows, and the truncation line
/// when the engine capped the group. Dumb: every label arrives built.
library;

import 'package:material_ui/material_ui.dart';

/// A headed block of result rows.
class SearchGroupSection extends StatelessWidget {
  const SearchGroupSection({
    required this.heading,
    required this.children,
    this.showAllLabel,
    this.onShowAll,
    this.truncatedLabel,
    super.key,
  });

  /// "Tracks (7)", already localised.
  final String heading;
  final List<Widget> children;

  /// "Show all 7" when collapsed rows remain; null hides the button.
  final String? showAllLabel;
  final VoidCallback? onShowAll;

  /// "Showing the first {count}. Refine your search." when capped.
  final String? truncatedLabel;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 16, 16, 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Row(
            children: <Widget>[
              Text(heading, style: text.titleSmall),
              const Spacer(),
              if (showAllLabel != null && onShowAll != null)
                TextButton(onPressed: onShowAll, child: Text(showAllLabel!)),
            ],
          ),
          ...children,
          if (truncatedLabel != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(0, 4, 0, 8),
              child: Text(
                truncatedLabel!,
                style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
              ),
            ),
        ],
      ),
    );
  }
}
