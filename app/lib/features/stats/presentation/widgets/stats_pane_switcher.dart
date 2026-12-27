// Delegates to shared [PaneSwitcher] for the Stats body below the tabs.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:material_ui/material_ui.dart';

/// Animated content swap for the Stats body below the tabs.
class StatsPaneSwitcher extends StatelessWidget {
  const StatsPaneSwitcher({required this.child, super.key});

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      PaneSwitcher(expand: false, child: child);
}
