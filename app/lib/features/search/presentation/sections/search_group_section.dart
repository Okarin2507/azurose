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
    this.wide,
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

  /// Optional desktop-wide flag from [SearchResultsSection].
  final bool? wide;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    // Large text on compact screens needs an ellipsizing heading row; desktop
    // and 100% compact keep the exact wireframe layout.
    final bool tightHeading =
        MediaQuery.sizeOf(context).width < 600 &&
        MediaQuery.textScalerOf(context).scale(1) > 1.3;
    final bool isWide = wide ?? MediaQuery.sizeOf(context).width >= 600;
    final TextStyle? headingStyle = text.titleSmall?.copyWith(
      fontWeight: FontWeight.w700,
      color: scheme.onSurfaceVariant,
    );
    return Padding(
      padding: EdgeInsets.fromLTRB(
        isWide ? 24 : 16,
        isWide ? 20 : 16,
        isWide ? 24 : 16,
        isWide ? 8 : 4,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          if (tightHeading)
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(
                    heading,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: headingStyle,
                  ),
                ),
                if (showAllLabel != null && onShowAll != null)
                  Flexible(
                    child: TextButton(
                      onPressed: onShowAll,
                      child: Text(
                        showAllLabel!,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ),
              ],
            )
          else
            Row(
              children: <Widget>[
                Text(heading, style: headingStyle),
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
