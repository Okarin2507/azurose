import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

const Color _seed = Color(0xFFFF6B35);

const List<AdaptiveDestination> _destinations = <AdaptiveDestination>[
  AdaptiveDestination(
    icon: Icon(AzuroseIcons.home),
    selectedIcon: Icon(AzuroseIcons.home),
    label: 'Home',
  ),
  AdaptiveDestination(icon: Icon(AzuroseIcons.libraryMusic), label: 'Library'),
  AdaptiveDestination(icon: Icon(AzuroseIcons.settings), label: 'Settings'),
];

const Key _bodyKey = Key('screen-body');
const Key _bottomKey = Key('bottom-slot');

class _Harness extends StatelessWidget {
  const _Harness({
    required this.onSelected,
    this.selectedIndex = 0,
    this.body,
    this.bottomBar,
    this.railDestinations,
    this.railSelectedIndex,
    this.onRailSelected,
    this.railCollapsed = false,
    this.showRailToggle = true,
    this.onRailMenuPressed,
    this.useRail = true,
  });

  final ValueChanged<int> onSelected;
  final int selectedIndex;
  final Widget? body;
  final Widget? bottomBar;
  final List<AdaptiveDestination>? railDestinations;
  final int? railSelectedIndex;
  final ValueChanged<int>? onRailSelected;
  final bool railCollapsed;
  final bool showRailToggle;
  final VoidCallback? onRailMenuPressed;
  final bool useRail;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      theme: buildTheme(seed: _seed, brightness: Brightness.light),
      home: AdaptiveScaffold(
        destinations: _destinations,
        selectedIndex: selectedIndex,
        onDestinationSelected: onSelected,
        railDestinations: railDestinations,
        railSelectedIndex: railSelectedIndex,
        onRailDestinationSelected: onRailSelected,
        railCollapsed: railCollapsed,
        showRailToggle: showRailToggle,
        onRailMenuPressed: onRailMenuPressed,
        useRail: useRail,
        body:
            body ??
            const ColoredBox(
              key: _bodyKey,
              color: Color(0xFF000000),
              child: Center(child: Text('Screen body')),
            ),
        bottomBar: bottomBar,
      ),
    );
  }
}

/// A stateful screen used to prove that the body survives a size-class change.
class _CounterBody extends StatefulWidget {
  const _CounterBody();

  @override
  State<_CounterBody> createState() => _CounterBodyState();
}

class _CounterBodyState extends State<_CounterBody> {
  int _count = 0;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Text('count: $_count'),
          FilledButton(
            onPressed: () => setState(() => _count += 1),
            child: const Text('increment'),
          ),
        ],
      ),
    );
  }
}

void main() {
  Future<void> pumpAtWidth(
    WidgetTester tester,
    double width, {
    ValueChanged<int>? onSelected,
    int selectedIndex = 0,
    Widget? body,
    Widget? bottomBar,
    List<AdaptiveDestination>? railDestinations,
    int? railSelectedIndex,
    ValueChanged<int>? onRailSelected,
    bool railCollapsed = false,
    bool showRailToggle = true,
    VoidCallback? onRailMenuPressed,
    bool useRail = true,
  }) async {
    tester.view.physicalSize = Size(width, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      _Harness(
        onSelected: onSelected ?? (int _) {},
        selectedIndex: selectedIndex,
        body: body,
        bottomBar: bottomBar,
        railDestinations: railDestinations,
        railSelectedIndex: railSelectedIndex,
        onRailSelected: onRailSelected,
        railCollapsed: railCollapsed,
        showRailToggle: showRailToggle,
        onRailMenuPressed: onRailMenuPressed,
        useRail: useRail,
      ),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('compact width uses a bottom NavigationBar', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 500);

    expect(find.byType(NavigationBar), findsOneWidget);
    expect(find.byType(NavigationRail), findsNothing);
    expect(find.byType(NavigationDrawer), findsNothing);
    expect(find.text('Screen body'), findsOneWidget);
    expect(find.text('Library'), findsOneWidget);
  });

  testWidgets('medium width labels only the selected rail destination', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 700);

    expect(find.byType(NavigationBar), findsNothing);
    expect(find.byType(NavigationDrawer), findsNothing);
    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.labelType, NavigationRailLabelType.selected);
    expect(rail.extended, isFalse);
    expect(rail.destinations, hasLength(3));
    expect(rail.selectedIndex, 0);
    expect(find.text('Screen body'), findsOneWidget);
  });

  testWidgets('expanded width uses a rail with every label', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 900);

    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.labelType, NavigationRailLabelType.all);
    expect(rail.extended, isFalse);
    expect(find.byType(NavigationDrawer), findsNothing);
    expect(find.text('Library'), findsOneWidget);
  });

  testWidgets('large width uses the extended NavigationRail', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 1300);

    expect(find.byType(NavigationBar), findsNothing);
    expect(find.byType(NavigationDrawer), findsNothing);
    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.extended, isTrue);
    expect(rail.labelType, NavigationRailLabelType.none);
    expect(rail.destinations, hasLength(3));
    expect(rail.selectedIndex, 0);
    expect(find.text('Screen body'), findsOneWidget);
    expect(find.text('Library'), findsOneWidget);
  });

  testWidgets('rail layouts put a 1 dp divider beside the rail', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 500);
    expect(find.byType(VerticalDivider), findsNothing);

    await pumpAtWidth(tester, 900);
    expect(find.byType(VerticalDivider), findsOneWidget);
    final VerticalDivider divider = tester.widget(find.byType(VerticalDivider));
    expect(divider.width, 1);
    expect(divider.thickness, 1);
  });

  testWidgets('extra-large width keeps the extended NavigationRail', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 1920);

    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.extended, isTrue);
    expect(find.byType(NavigationBar), findsNothing);
    expect(find.byType(NavigationDrawer), findsNothing);
    // The official extended width (UX_SPEC carried over from P4: 256 dp,
    // not the spec draft's 220 dp).
    expect(tester.getSize(find.byType(NavigationRail)).width, 256);
  });

  testWidgets('a collapsed rail falls back to the labelled 80 dp rail', (
    WidgetTester tester,
  ) async {
    var menuPresses = 0;
    await pumpAtWidth(
      tester,
      1440,
      railCollapsed: true,
      onRailMenuPressed: () {
        menuPresses++;
      },
    );

    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.extended, isFalse);
    expect(rail.labelType, NavigationRailLabelType.all);
    // Content-sized labelled rail (official NavigationRail): at least the
    // 80 dp minimum, under the 256 dp extended width.
    final double width = tester.getSize(find.byType(NavigationRail)).width;
    expect(width, greaterThanOrEqualTo(80));
    expect(width, lessThan(256));

    await tester.tap(find.byIcon(AzuroseIcons.menu));
    await tester.pump();
    expect(menuPresses, 1);
  });

  testWidgets('the menu button exists only with a callback, on Large', (
    WidgetTester tester,
  ) async {
    // No callback at Large: no leading menu button.
    await pumpAtWidth(tester, 1440);
    expect(find.byIcon(AzuroseIcons.menu), findsNothing);

    // Callback at Expanded: the rail is not extended, so no menu button.
    await pumpAtWidth(tester, 900, onRailMenuPressed: () {});
    expect(find.byIcon(AzuroseIcons.menu), findsNothing);

    // Callback at Large extended: menu button at the rail top.
    await pumpAtWidth(tester, 1440, onRailMenuPressed: () {});
    expect(find.byIcon(AzuroseIcons.menu), findsOneWidget);
  });

  testWidgets('rail destinations replace the rail set, never the bar set', (
    WidgetTester tester,
  ) async {
    const List<AdaptiveDestination> railOnly = <AdaptiveDestination>[
      AdaptiveDestination(icon: Icon(AzuroseIcons.home), label: 'Home'),
      AdaptiveDestination(icon: Icon(AzuroseIcons.settings), label: 'Settings'),
    ];
    final List<int> barTaps = <int>[];
    final List<int> railTaps = <int>[];

    // Compact: the bar keeps every destination, Library included, and
    // reports indices into the full list.
    await pumpAtWidth(
      tester,
      500,
      onSelected: barTaps.add,
      onRailSelected: railTaps.add,
      selectedIndex: 1,
      railDestinations: railOnly,
    );
    NavigationBar bar = tester.widget(find.byType(NavigationBar));
    expect(bar.destinations, hasLength(3));
    expect(bar.selectedIndex, 1);
    expect(find.text('Library'), findsOneWidget);

    // Rail width: only the rail set shows; a null rail index (the current
    // route has no rail item) highlights nothing instead of falling back
    // to selectedIndex, and taps report rail indices to the rail callback.
    await pumpAtWidth(
      tester,
      900,
      onSelected: barTaps.add,
      onRailSelected: railTaps.add,
      selectedIndex: 1,
      railDestinations: railOnly,
    );
    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.destinations, hasLength(2));
    expect(rail.selectedIndex, isNull);
    expect(find.text('Library'), findsNothing);

    await tester.tap(find.byIcon(AzuroseIcons.settings));
    await tester.pumpAndSettle();
    expect(railTaps, <int>[1]);
    expect(barTaps, isEmpty);

    // A non-null rail index highlights within the rail list.
    await pumpAtWidth(
      tester,
      900,
      selectedIndex: 1,
      railDestinations: railOnly,
      railSelectedIndex: 1,
    );
    final NavigationRail selected = tester.widget(find.byType(NavigationRail));
    expect(selected.selectedIndex, 1);
  });

  testWidgets('showRailToggle false hides the menu button at Large', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(
      tester,
      1440,
      showRailToggle: false,
      onRailMenuPressed: () {},
    );

    expect(find.byIcon(AzuroseIcons.menu), findsNothing);
    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.leading, isNull);
  });

  testWidgets('the bottom slot spans the window at every size class', (
    WidgetTester tester,
  ) async {
    const Widget slot = SizedBox(
      key: _bottomKey,
      height: 88,
      child: Center(child: Text('Player bar')),
    );

    for (final double width in <double>[500, 700, 900, 1300, 1920]) {
      await pumpAtWidth(tester, width, bottomBar: slot);

      final Rect slotRect = tester.getRect(find.byKey(_bottomKey));
      final Rect bodyRect = tester.getRect(find.byKey(_bodyKey));
      expect(slotRect.left, 0, reason: 'slot starts at the window edge');
      expect(slotRect.width, width, reason: 'slot spans the whole window');
      expect(slotRect.height, 88);
      expect(bodyRect.bottom, slotRect.top, reason: 'body sits above the slot');
      expect(bodyRect.bottom, lessThanOrEqualTo(slotRect.top));

      if (width < 600) {
        final Rect barRect = tester.getRect(find.byType(NavigationBar));
        expect(find.byType(NavigationRail), findsNothing);
        expect(
          slotRect.bottom,
          barRect.top,
          reason: 'the compact NavigationBar stays under the slot',
        );
      } else {
        final Rect railRect = tester.getRect(find.byType(NavigationRail));
        expect(find.byType(NavigationBar), findsNothing);
        expect(
          railRect.bottom,
          slotRect.top,
          reason: 'the rail ends above the slot at $width dp',
        );
        expect(railRect.top, bodyRect.top);
        expect(slotRect.bottom, 900);
      }
    }
  });

  testWidgets('bar taps and rail taps reach onDestinationSelected', (
    WidgetTester tester,
  ) async {
    final List<int> tapped = <int>[];
    await pumpAtWidth(tester, 500, onSelected: tapped.add);

    await tester.tap(find.text('Library'));
    await tester.pumpAndSettle();
    expect(tapped, <int>[1]);

    tester.view.physicalSize = const Size(900, 900);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(AzuroseIcons.settings));
    await tester.pumpAndSettle();
    expect(tapped, <int>[1, 2]);
  });

  testWidgets('follows the selected index it is given', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 500, selectedIndex: 2);

    final NavigationBar bar = tester.widget(find.byType(NavigationBar));
    expect(bar.selectedIndex, 2);
  });

  testWidgets('useRail false hides the rail on wide while keeping the compact bar', (
    WidgetTester tester,
  ) async {
    for (final double width in <double>[700, 900, 1300, 1920]) {
      await pumpAtWidth(tester, width, useRail: false);

      expect(find.byType(NavigationRail), findsNothing, reason: '$width dp');
      expect(find.byType(NavigationBar), findsNothing, reason: '$width dp');
      expect(find.byType(VerticalDivider), findsNothing, reason: '$width dp');
      expect(find.text('Screen body'), findsOneWidget);
      expect(tester.getSize(find.byKey(_bodyKey)).width, width);
    }

    await pumpAtWidth(tester, 500, useRail: false);
    expect(find.byType(NavigationBar), findsOneWidget);
    expect(find.byType(NavigationRail), findsNothing);
    expect(find.text('Library'), findsOneWidget);
  });

  testWidgets('a stateful body survives resizing through every size class', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(
      tester,
      500,
      body: const _CounterBody(),
      bottomBar: const SizedBox(key: _bottomKey, height: 88),
    );

    await tester.tap(find.text('increment'));
    await tester.pumpAndSettle();
    expect(find.text('count: 1'), findsOneWidget);

    for (final double width in <double>[700, 900, 1300, 1920]) {
      tester.view.physicalSize = Size(width, 900);
      await tester.pumpAndSettle();
      expect(
        find.text('count: 1'),
        findsOneWidget,
        reason: 'the body state was lost when resizing to $width dp',
      );
      expect(find.byType(NavigationRail), findsOneWidget);
      expect(find.byKey(_bottomKey), findsOneWidget);
      expect(tester.getRect(find.byKey(_bottomKey)).width, width);
    }

    await tester.tap(find.text('increment'));
    await tester.pumpAndSettle();
    expect(find.text('count: 2'), findsOneWidget);
  });
}
