import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// One destination of an [AdaptiveScaffold].
///
/// The same three fields feed [NavigationBar] and [NavigationRail], so a
/// destination is declared once and re-used at every window size (§3.6: one
/// design, navigation switches with the window).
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
/// | Window width | Navigation | UX-D2 class |
/// |---|---|---|
/// | < 600 dp | [NavigationBar] at the bottom | compact |
/// | 600–839 dp | [NavigationRail], selected label only | medium |
/// | 840–1199 dp | [NavigationRail], all labels | expanded |
/// | ≥ 1200 dp | extended [NavigationRail] (`extended: true`) | large / extra-large |
///
/// The body keeps one position in the tree and one [GlobalKey] for the life of
/// the state, so a stateful screen survives a resize that swaps the navigation
/// component. An optional [bottomBar] spans the whole window below the body and
/// the rail, and above the compact [NavigationBar]; the app shell puts the
/// player bar there (UX_SPEC §2.4). The widget is otherwise dumb: it owns no
/// business logic, it only picks the component and forwards [selectedIndex] and
/// [onDestinationSelected] (§3.8 Dart rule 2). Supporting panes and app bars
/// belong to the app shell, not here.
///
/// WP5.1 adds the Large rail's collapse state (UX-D2, UX-D30): with
/// [railCollapsed] the extended rail falls back to the 80 dp labelled rail
/// (the app shell sets it while the supporting pane is open), and an optional
/// [onRailMenuPressed] puts the official menu `IconButton` at the rail's top
/// (`leading`) so the user can toggle the state. The menu button exists only
/// in the extended-rail classes, where collapsing means something.
class AdaptiveScaffold extends StatefulWidget {
  /// Creates an adaptive navigation scaffold.
  const AdaptiveScaffold({
    required this.destinations,
    required this.selectedIndex,
    required this.onDestinationSelected,
    required this.body,
    this.bottomBar,
    this.railCollapsed = false,
    this.onRailMenuPressed,
    this.railMenuTooltip,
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

  /// An optional full-width strip below the body and the rail, above the
  /// compact [NavigationBar] (the app puts its player bar here).
  final Widget? bottomBar;

  /// Collapse the extended (Large) rail to the 80 dp labelled rail.
  ///
  /// Ignored below the Large class and on the compact bar, where there is no
  /// extended rail to collapse.
  final bool railCollapsed;

  /// Called when the rail's menu button is pressed (Large classes only).
  ///
  /// Null hides the menu button.
  final VoidCallback? onRailMenuPressed;

  /// Tooltip of the rail menu button; the app localises it.
  final String? railMenuTooltip;

  @override
  State<AdaptiveScaffold> createState() => _AdaptiveScaffoldState();
}

class _AdaptiveScaffoldState extends State<AdaptiveScaffold> {
  /// Keeps the screen body's element (and its state) alive when the navigation
  /// component changes with the window size class.
  final GlobalKey _bodyKey = GlobalKey();

  @override
  Widget build(BuildContext context) {
    final WindowSizeClass sizeClass = WindowSizeClass.fromWidth(
      MediaQuery.sizeOf(context).width,
    );
    final NavigationRail? rail = switch (sizeClass.navigation) {
      AdaptiveNavigation.bar => null,
      AdaptiveNavigation.rail => _buildRail(
        labelType: NavigationRailLabelType.selected,
      ),
      AdaptiveNavigation.railWithLabels => _buildRail(
        labelType: NavigationRailLabelType.all,
      ),
      AdaptiveNavigation.extendedRail =>
        widget.railCollapsed
            ? _buildRail(labelType: NavigationRailLabelType.all, leading: true)
            : _buildRail(
                labelType: NavigationRailLabelType.none,
                extended: true,
                leading: true,
              ),
    };

    return Scaffold(
      body: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Expanded(
            child: Row(
              children: <Widget>[
                ?rail,
                Expanded(
                  child: KeyedSubtree(key: _bodyKey, child: widget.body),
                ),
              ],
            ),
          ),
          ?widget.bottomBar,
        ],
      ),
      bottomNavigationBar: sizeClass.navigation == AdaptiveNavigation.bar
          ? _buildBar()
          : null,
    );
  }

  Widget _buildBar() {
    return NavigationBar(
      selectedIndex: widget.selectedIndex,
      onDestinationSelected: widget.onDestinationSelected,
      destinations: <Widget>[
        for (final AdaptiveDestination destination in widget.destinations)
          NavigationDestination(
            icon: destination.icon,
            selectedIcon: destination.selectedIcon,
            label: destination.label,
          ),
      ],
    );
  }

  NavigationRail _buildRail({
    required NavigationRailLabelType labelType,
    bool extended = false,
    bool leading = false,
  }) {
    return NavigationRail(
      selectedIndex: widget.selectedIndex,
      onDestinationSelected: widget.onDestinationSelected,
      extended: extended,
      labelType: labelType,
      leading: leading && widget.onRailMenuPressed != null
          ? IconButton(
              icon: const Icon(AzuroseIcons.menu),
              tooltip: widget.railMenuTooltip,
              onPressed: widget.onRailMenuPressed,
            )
          : null,
      destinations: <NavigationRailDestination>[
        for (final AdaptiveDestination destination in widget.destinations)
          NavigationRailDestination(
            icon: destination.icon,
            selectedIcon: destination.selectedIcon,
            label: Text(destination.label),
          ),
      ],
    );
  }
}
