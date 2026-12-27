// Delegates to shared [PaneSwitcher] for the YouTube Music destination body.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:material_ui/material_ui.dart';

/// Animated content swap for the YTM destination body.
class YtmPaneSwitcher extends StatelessWidget {
  const YtmPaneSwitcher({required this.child, super.key});

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  @override
  Widget build(BuildContext context) => PaneSwitcher(child: child);
}
