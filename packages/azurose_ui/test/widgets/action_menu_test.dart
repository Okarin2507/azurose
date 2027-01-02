import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  const Color seed = Color(0xFF4C7EFF);

  Widget wrap(Widget child, {Size size = const Size(1000, 700)}) => MediaQuery(
    data: MediaQueryData(size: size),
    child: MaterialApp(
      theme: buildTheme(seed: seed, brightness: Brightness.dark),
      home: Scaffold(body: Center(child: child)),
    ),
  );

  testWidgets('wide ActionMenuButton opens anchored menu with selected check', (
    WidgetTester tester,
  ) async {
    String? picked;
    await tester.pumpWidget(
      wrap(
        ActionMenuButton(
          tooltip: 'Sort',
          triggerBuilder:
              (
                BuildContext context,
                VoidCallback toggle,
                bool isOpen,
                FocusNode focusNode,
              ) => FilledButton.tonal(
                focusNode: focusNode,
                onPressed: toggle,
                child: const Text('Sort: Name'),
              ),
          sectionsBuilder: () => <UiMenuSection>[
            UiMenuSection(
              actions: <UiMenuAction>[
                UiMenuAction(
                  label: 'Name',
                  selected: true,
                  onSelected: () => picked = 'name',
                ),
                UiMenuAction(
                  label: 'Date added',
                  onSelected: () => picked = 'date',
                ),
              ],
            ),
          ],
        ),
      ),
    );

    await tester.tap(find.text('Sort: Name'));
    await tester.pumpAndSettle();

    expect(find.text('Name'), findsOneWidget);
    expect(find.text('Date added'), findsOneWidget);
    expect(find.byIcon(AzuroseIcons.check), findsOneWidget);

    await tester.tap(find.text('Date added'));
    await tester.pumpAndSettle();
    expect(picked, 'date');
  });

  testWidgets('compact ActionMenuButton opens modal bottom sheet with check', (
    WidgetTester tester,
  ) async {
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(420, 800);
    addTearDown(tester.view.reset);

    bool selectedTriggered = false;
    await tester.pumpWidget(
      wrap(
        ActionMenuButton(
          tooltip: 'More options',
          sectionsBuilder: () => <UiMenuSection>[
            UiMenuSection(
              actions: <UiMenuAction>[
                UiMenuAction(
                  label: 'Shuffle',
                  icon: AzuroseIcons.shuffle,
                  selected: true,
                  onSelected: () => selectedTriggered = true,
                ),
              ],
            ),
          ],
        ),
        size: const Size(420, 800),
      ),
    );

    await tester.tap(find.byIcon(AzuroseIcons.moreVert));
    await tester.pumpAndSettle();

    expect(find.text('More options'), findsOneWidget);
    expect(find.text('Shuffle'), findsOneWidget);
    expect(find.byIcon(AzuroseIcons.check), findsOneWidget);

    await tester.tap(find.text('Shuffle'));
    await tester.pumpAndSettle();
    expect(selectedTriggered, isTrue);
  });
}
