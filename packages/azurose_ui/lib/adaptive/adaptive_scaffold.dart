import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:material_ui/material_ui.dart';

/// One destination of an [AdaptiveScaffold].
///
/// The same three fields feed [NavigationBar], [NavigationRail] and
/// [NavigationDrawer], so a destination is declared once and re-used at every
/// window size (§3.6: one design, navigation switches with the window).
@immutable
class AdaptiveDestination {
  /// Creates a navigation destination.
  const AdaptiveDestination({
    required this.icon,
    this.selectedIcon,
    required this.label,
  });

  /// The icon shown when the destination is not selected.
  final Widget icon;

  /// The icon shown when the destination is selected. Defaults to [icon].
  final Widget? selectedIcon;

  /// The destination's label, from the app's localised strings.
  final String label;
}

/// The app's navigation scaffold: the official Material navigation component
/// for the current window size class, plus the screen body.
///
/// | Window width | Navigation | §3.6 |
/// |---|---|---|
/// | < 600 dp | [NavigationBar] | compact |
/// | 600–839 dp | [NavigationRail], icons only | medium |
/// | 840–1199 dp | [NavigationRail], icons and labels | expanded |
/// | ≥ 1200 dp | [NavigationDrawer], always visible | large / extra-large |
///
/// The widget is dumb: it owns no state and no business logic, it only picks
/// the component and forwards [selectedIndex] and [onDestinationSelected]
/// (§3.8 Dart rule 2). Player bars, supporting panes and app bars belong to the
/// app shell, not here.
class AdaptiveScaffold extends StatelessWidget {
  /// Creates an adaptive navigation scaffold.
  const AdaptiveScaffold({
    required this.destinations,
    required this.selectedIndex,
    required this.onDestinationSelected,
    required this.body,
    super.key,
  });

  /// The top-level destinations, in display order.
  final List<AdaptiveDestination> destinations;

  /// The index of the selected destination in [destinations].
  final int selectedIndex;

  /// Called when the user picks a destination.
  final ValueChanged<int> onDestinationSelected;

  /// The screen for [selectedIndex].
  final Widget body;

  @override
  Widget build(BuildContext context) {
    final WindowSizeClass sizeClass = WindowSizeClass.fromWidth(
      MediaQuery.sizeOf(context).width,
    );
    return switch (sizeClass.navigation) {
      AdaptiveNavigation.bar => _buildBar(),
      AdaptiveNavigation.rail => _buildRail(labels: false),
      AdaptiveNavigation.railWithLabels => _buildRail(labels: true),
      AdaptiveNavigation.drawer => _buildDrawer(),
    };
  }

  Widget _buildBar() {
    return Scaffold(
      body: body,
      bottomNavigationBar: NavigationBar(
        selectedIndex: selectedIndex,
        onDestinationSelected: onDestinationSelected,
        destinations: <Widget>[
          for (final AdaptiveDestination destination in destinations)
            NavigationDestination(
              icon: destination.icon,
              selectedIcon: destination.selectedIcon,
              label: destination.label,
            ),
        ],
      ),
    );
  }

  Widget _buildRail({required bool labels}) {
    return Scaffold(
      body: Row(
        children: <Widget>[
          NavigationRail(
            selectedIndex: selectedIndex,
            onDestinationSelected: onDestinationSelected,
            labelType: labels
                ? NavigationRailLabelType.all
                : NavigationRailLabelType.none,
            destinations: <NavigationRailDestination>[
              for (final AdaptiveDestination destination in destinations)
                NavigationRailDestination(
                  icon: destination.icon,
                  selectedIcon: destination.selectedIcon,
                  label: Text(destination.label),
                ),
            ],
          ),
          Expanded(child: body),
        ],
      ),
    );
  }

  Widget _buildDrawer() {
    return Scaffold(
      body: Row(
        children: <Widget>[
          NavigationDrawer(
            selectedIndex: selectedIndex,
            onDestinationSelected: onDestinationSelected,
            children: <Widget>[
              for (final AdaptiveDestination destination in destinations)
                NavigationDrawerDestination(
                  icon: destination.icon,
                  selectedIcon: destination.selectedIcon,
                  label: Text(destination.label),
                ),
            ],
          ),
          Expanded(child: body),
        ],
      ),
    );
  }
}
