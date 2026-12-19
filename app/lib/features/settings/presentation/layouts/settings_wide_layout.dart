/// The wide settings layout (UX_SPEC §4.8, Expanded/Large): group list on the left,
/// search field above a centered 880 dp detail column (iced 1.0's settings
/// content width) on the right.
library;

import 'package:material_ui/material_ui.dart';

/// List-detail arrangement for wide windows.
class SettingsWideLayout extends StatelessWidget {
  const SettingsWideLayout({
    required this.groupList,
    required this.searchField,
    required this.content,
    super.key,
  });

  /// The content column cap (iced 1.0 `MAX_SETTINGS_WIDTH`).
  static const double maxContentWidth = 880;

  /// Horizontal breathing room around the centered detail column.
  static const double horizontalPadding = 24;

  /// The group list pane (fixed width).
  final Widget groupList;

  /// The settings search field above the detail.
  final Widget searchField;

  /// The detail: a group section, or the flat search results.
  final Widget content;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        SizedBox(
          width: 300,
          child: Material(color: scheme.surfaceContainerLow, child: groupList),
        ),
        VerticalDivider(
          width: 1,
          color: scheme.outlineVariant.withValues(alpha: 0.45),
        ),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Padding(
                padding: const EdgeInsets.fromLTRB(
                  horizontalPadding,
                  12,
                  horizontalPadding,
                  4,
                ),
                child: Align(
                  alignment: Alignment.topCenter,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      maxWidth: maxContentWidth,
                    ),
                    child: searchField,
                  ),
                ),
              ),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: horizontalPadding,
                  ),
                  child: Align(
                    alignment: Alignment.topCenter,
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(
                        maxWidth: maxContentWidth,
                      ),
                      child: content,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
