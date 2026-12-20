/// The wide playlists layout (UX_SPEC §4.4): the S5 master list in a tonal
/// `surfaceContainerLow` pane beside the S6 detail pane, separated by a hairline
/// `outlineVariant` divider.
library;

import 'package:material_ui/material_ui.dart';

/// List-detail arrangement for Expanded and wider windows.
class PlaylistsWideLayout extends StatelessWidget {
  const PlaylistsWideLayout({
    required this.master,
    required this.detail,
    super.key,
  });

  /// The S5 master list.
  final Widget master;

  /// The selected S6 detail pane.
  final Widget detail;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        SizedBox(
          width: 272,
          child: Material(color: scheme.surfaceContainerLow, child: master),
        ),
        VerticalDivider(
          width: 1,
          color: scheme.outlineVariant.withValues(alpha: 0.45),
        ),
        Expanded(child: detail),
      ],
    );
  }
}
