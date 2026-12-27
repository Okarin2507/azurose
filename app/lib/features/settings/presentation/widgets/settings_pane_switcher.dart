// Delegates to shared [PaneSwitcher] for the wide Settings detail column.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:material_ui/material_ui.dart';

/// Animated content swap for the wide Settings detail column.
class SettingsPaneSwitcher extends StatelessWidget {
  const SettingsPaneSwitcher({required this.child, super.key});

  /// Usually a `KeyedSubtree`; a changed key triggers the transition.
  final Widget child;

  @override
  Widget build(BuildContext context) => PaneSwitcher(child: child);
}
