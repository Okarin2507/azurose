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
///
/// WP5.19a adds rail-only destinations: a shell whose rail set differs from
/// its compact bar set (the desktop shell omits Search from the rail, because
/// the title-bar search field replaces it) passes [railDestinations] with a
/// nullable [railSelectedIndex] (`null` highlights nothing, which
/// [NavigationRail] allows) and an [onRailDestinationSelected] that maps rail
/// indices back to routes. [showRailToggle] false hides the menu button even
/// when a callback is given, for a fixed compact rail with no toggle.
class AdaptiveScaffold extends StatefulWidget {
  /// Creates an adaptive navigation scaffold.
  const AdaptiveScaffold({
    required this.destinations,
    required this.selectedIndex,
    required this.onDestinationSelected,
    required this.body,
    this.bottomBar,
    this.railDestinations,
    this.railSelectedIndex,
    this.onRailDestinationSelected,
    this.railCollapsed = false,
    this.showRailToggle = true,
    this.onRailMenuPressed,
    this.railMenuTooltip,
    this.useRail = true,
    super.key,
  }) : assert(
         railDestinations == null ||
             railSelectedIndex == null ||
             (railSelectedIndex >= 0 &&
                 railSelectedIndex < railDestinations.length),
         'railSelectedIndex must index railDestinations',
       );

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

  /// Rail-only destinations, or null to use [destinations] for the rail too.
  ///
  /// The compact [NavigationBar] always uses [destinations]; a shell whose
  /// rail omits a destination (WP5.19a: desktop omits Search) passes the
  /// shorter list here.
  final List<AdaptiveDestination>? railDestinations;

  /// The selected index within [railDestinations], or null for no highlight.
  ///
  /// Used only when [railDestinations] is set (otherwise [selectedIndex]
  /// applies to the rail as well). Null is the case where the current route
  /// has no rail item, e.g. `/search` on desktop.
  final int? railSelectedIndex;

  /// Called when a rail destination is picked, with its index in
  /// [railDestinations] (or in [destinations] when that is null).
  ///
  /// Null falls back to [onDestinationSelected].
  final ValueChanged<int>? onRailDestinationSelected;

  /// Collapse the extended (Large) rail to the 80 dp labelled rail.
  ///
  /// Ignored below the Large class and on the compact bar, where there is no
  /// extended rail to collapse.
  final bool railCollapsed;

  /// Whether the rail's expand/collapse menu button may show.
  ///
  /// False hides it even when [onRailMenuPressed] is given, for a fixed
  /// compact rail with no toggle (WP5.19a); the default keeps the WP5.1
  /// toggle for callers that pass a callback.
  final bool showRailToggle;

  /// Called when the rail's menu button is pressed (Large classes only).
  ///
  /// Null hides the menu button.
  final VoidCallback? onRailMenuPressed;

  /// Tooltip of the rail menu button; the app localises it.
  final String? railMenuTooltip;

  /// Whether medium/expanded/large widths show a [NavigationRail].
  ///
  /// Defaults to true. A desktop shell with its own horizontal top bar
  /// (D-33, WP5.22) passes false: the rail and its divider disappear above
  /// the compact class while the compact [NavigationBar] stays unchanged.
  final bool useRail;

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
    final NavigationRail? rail = !widget.useRail
        ? null
        : switch (sizeClass.navigation) {
            AdaptiveNavigation.bar => null,
            AdaptiveNavigation.rail => _buildRail(
              labelType: NavigationRailLabelType.selected,
            ),
            AdaptiveNavigation.railWithLabels => _buildRail(
              labelType: NavigationRailLabelType.all,
            ),
            AdaptiveNavigation.extendedRail =>
              widget.railCollapsed
                  ? _buildRail(
                      labelType: NavigationRailLabelType.all,
                      leading: true,
                    )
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
                if (rail != null) const VerticalDivider(width: 1, thickness: 1),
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
    final List<AdaptiveDestination> railDestinations =
        widget.railDestinations ?? widget.destinations;
    // With rail-only destinations the nullable rail index is authoritative
    // (null = the current route has no rail item); without them the shared
    // selectedIndex drives both components.
    final int? railSelectedIndex = widget.railDestinations != null
        ? widget.railSelectedIndex
        : widget.selectedIndex;
    return NavigationRail(
      selectedIndex: railSelectedIndex,
      onDestinationSelected:
          widget.onRailDestinationSelected ?? widget.onDestinationSelected,
      extended: extended,
      labelType: labelType,
      leading:
          leading && widget.showRailToggle && widget.onRailMenuPressed != null
          ? IconButton(
              icon: const Icon(AzuroseIcons.menu),
              tooltip: widget.railMenuTooltip,
              onPressed: widget.onRailMenuPressed,
            )
          : null,
      destinations: <NavigationRailDestination>[
        for (final AdaptiveDestination destination in railDestinations)
          NavigationRailDestination(
            icon: destination.icon,
            selectedIcon: destination.selectedIcon,
            label: Text(destination.label),
          ),
      ],
    );
  }
}
