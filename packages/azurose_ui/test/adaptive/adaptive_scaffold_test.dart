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

class _Harness extends StatelessWidget {
  const _Harness({required this.onSelected, this.selectedIndex = 0, this.body});

  final ValueChanged<int> onSelected;
  final int selectedIndex;
  final Widget? body;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      theme: buildTheme(seed: _seed, brightness: Brightness.light),
      home: AdaptiveScaffold(
        destinations: _destinations,
        selectedIndex: selectedIndex,
        onDestinationSelected: onSelected,
        body:
            body ??
            const ColoredBox(
              color: Color(0xFF000000),
              child: Center(child: Text('Screen body')),
            ),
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
  }) async {
    tester.view.physicalSize = Size(width, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      _Harness(
        onSelected: onSelected ?? (int _) {},
        selectedIndex: selectedIndex,
        body: body,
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

  testWidgets('extra-large width keeps the extended NavigationRail', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 1920);

    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.extended, isTrue);
    expect(find.byType(NavigationBar), findsNothing);
    expect(find.byType(NavigationDrawer), findsNothing);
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

  testWidgets('a stateful body survives resizing through every size class', (
    WidgetTester tester,
  ) async {
    await pumpAtWidth(tester, 500, body: const _CounterBody());

    await tester.tap(find.text('increment'));
    await tester.pumpAndSettle();
    expect(find.text('count: 1'), findsOneWidget);

    for (final double width in <double>[700, 900, 1300]) {
      tester.view.physicalSize = Size(width, 900);
      await tester.pumpAndSettle();
      expect(
        find.text('count: 1'),
        findsOneWidget,
        reason: 'the body state was lost when resizing to $width dp',
      );
      expect(find.byType(NavigationRail), findsOneWidget);
    }

    await tester.tap(find.text('increment'));
    await tester.pumpAndSettle();
    expect(find.text('count: 2'), findsOneWidget);
  });
}
