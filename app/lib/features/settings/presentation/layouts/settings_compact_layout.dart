/// The compact settings layout (UX_SPEC §4.8): page 1 is the heading and search field
/// above the group list (search results in place of the list); a group page is the
/// section alone under the app bar the page provides.
library;

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart';

/// Index-or-group arrangement for compact windows.
class SettingsCompactLayout extends StatelessWidget {
  const SettingsCompactLayout({
    required this.isIndex,
    required this.header,
    required this.indexBody,
    required this.groupBody,
    super.key,
  });

  /// Whether the route is the settings index (`/settings`, no group).
  final bool isIndex;

  /// Heading + search field, shown only on the index.
  final Widget header;

  /// The index body: the group list, or the flat search results while searching.
  final Widget indexBody;

  /// The group page body.
  final Widget groupBody;

  @override
  Widget build(BuildContext context) {
    if (!isIndex) {
      return groupBody;
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        header,
        Expanded(child: indexBody),
      ],
    );
  }
}
