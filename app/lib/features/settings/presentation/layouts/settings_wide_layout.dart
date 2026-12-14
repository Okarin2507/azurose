/// The wide settings layout (UX_SPEC §4.8, Expanded/Large): group list on the left,
/// search field on top of the detail pane on the right.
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

  /// The group list pane (fixed width).
  final Widget groupList;

  /// The settings search field above the detail.
  final Widget searchField;

  /// The detail: a group section, or the flat search results.
  final Widget content;

  @override
  Widget build(BuildContext context) {
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        SizedBox(width: 300, child: groupList),
        const VerticalDivider(width: 1),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
                child: searchField,
              ),
              Expanded(child: content),
            ],
          ),
        ),
      ],
    );
  }
}
