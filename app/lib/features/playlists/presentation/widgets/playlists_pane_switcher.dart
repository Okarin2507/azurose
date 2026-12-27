// Delegates to shared [PaneSwitcher] for desktop Playlists pane changes.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:material_ui/material_ui.dart';

/// Animated content swap for the wide Playlists detail pane.
class PlaylistsPaneSwitcher extends StatelessWidget {
  const PlaylistsPaneSwitcher({
    required this.child,
    this.expand = true,
    super.key,
  });

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  /// Fill the parent's bounded constraints (true inside the wide detail pane).
  final bool expand;

  @override
  Widget build(BuildContext context) =>
      PaneSwitcher(expand: expand, child: child);
}
