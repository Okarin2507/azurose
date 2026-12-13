/// ActionMenuButton: MenuAnchor on wide windows, bottom sheet on compact
/// (WP5.0, UX_SPEC §3.2 O1).
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('wide windows open a MenuAnchor and run the action', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(800, 600);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    int played = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: ActionMenuButton(
              tooltip: 'More options',
              sections: <UiMenuSection>[
                UiMenuSection(
                  actions: <UiMenuAction>[
                    UiMenuAction(
                      label: 'Play',
                      icon: AzuroseIcons.playArrow,
                      onSelected: () => played++,
                    ),
                    const UiMenuAction(
                      label: 'Disabled',
                      enabled: false,
                      onSelected: _noop,
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.byIcon(AzuroseIcons.moreVert));
    await tester.pumpAndSettle();

    expect(find.byType(MenuItemButton), findsNWidgets(2));
    final MenuItemButton disabled = tester.widget<MenuItemButton>(
      find.widgetWithText(MenuItemButton, 'Disabled'),
    );
    expect(disabled.onPressed, isNull);

    await tester.tap(find.text('Play'));
    await tester.pumpAndSettle();
    expect(played, 1);
  });

  testWidgets('an external controller opens the menu', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(800, 600);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final ActionMenuController controller = ActionMenuController();
    tester.view.physicalSize = const Size(800, 600);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: ActionMenuButton(
              controller: controller,
              tooltip: 'More options',
              sections: <UiMenuSection>[
                UiMenuSection(
                  actions: <UiMenuAction>[
                    UiMenuAction(
                      label: 'Play',
                      shortcutActivator: const SingleActivator(
                        LogicalKeyboardKey.enter,
                        control: true,
                      ),
                      onSelected: () {},
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );

    controller.open();
    await tester.pumpAndSettle();
    expect(find.text('Play'), findsOneWidget);
    expect(
      tester.widget<MenuItemButton>(find.byType(MenuItemButton)).shortcut,
      isNotNull,
    );
  });

  testWidgets('opening an empty menu does nothing at either width', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(800, 600);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final ActionMenuController controller = ActionMenuController();
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: ActionMenuButton(
              controller: controller,
              tooltip: 'More options',
              sections: const <UiMenuSection>[
                UiMenuSection(actions: <UiMenuAction>[]),
              ],
            ),
          ),
        ),
      ),
    );

    controller.open();
    await tester.pumpAndSettle();
    expect(find.byType(MenuItemButton), findsNothing);
    expect(find.byType(BottomSheet), findsNothing);

    tester.view.physicalSize = const Size(400, 800);
    await tester.pumpAndSettle();
    controller.open();
    await tester.pumpAndSettle();
    expect(find.byType(BottomSheet), findsNothing);
  });

  testWidgets('compact windows open the modal bottom sheet', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(400, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    int played = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: ActionMenuButton(
              tooltip: 'More options',
              sections: <UiMenuSection>[
                UiMenuSection(
                  actions: <UiMenuAction>[
                    UiMenuAction(
                      label: 'Play',
                      icon: AzuroseIcons.playArrow,
                      onSelected: () => played++,
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );

    await tester.tap(find.byIcon(AzuroseIcons.moreVert));
    await tester.pumpAndSettle();

    expect(find.byType(BottomSheet), findsOneWidget);
    expect(find.text('Play'), findsOneWidget);
    await tester.tap(find.text('Play'));
    await tester.pumpAndSettle();
    expect(played, 1);
  });
}

void _noop() {}
