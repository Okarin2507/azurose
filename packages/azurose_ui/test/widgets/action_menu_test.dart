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

  testWidgets('wide menu is lazy until opened and builds sections on demand', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(800, 600);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    int builds = 0;
    final ActionMenuController controller = ActionMenuController();
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: ActionMenuButton(
              controller: controller,
              tooltip: 'More options',
              sectionsBuilder: () {
                builds++;
                return <UiMenuSection>[
                  UiMenuSection(
                    actions: <UiMenuAction>[
                      UiMenuAction(label: 'Play', onSelected: () {}),
                    ],
                  ),
                ];
              },
            ),
          ),
        ),
      ),
    );

    expect(
      find.descendant(
        of: find.byType(ActionMenuButton),
        matching: find.byType(MenuAnchor),
      ),
      findsNothing,
    );
    expect(builds, 0);
    expect(find.byType(IconButton), findsOneWidget);

    controller.open();
    await tester.pumpAndSettle();
    expect(builds, 1);
    expect(find.byType(MenuAnchor), findsOneWidget);
    expect(find.text('Play'), findsOneWidget);

    // Closing clears cached sections; resizing to compact before post-frame
    // open never throws on a detached MenuAnchor.
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(find.text('Play'), findsNothing);

    controller.open();
    tester.view.physicalSize = const Size(400, 800);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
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
                      shortcut: 'Enter',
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
    // Compact bottom sheets never display desktop keyboard shortcut hints.
    expect(find.text('Enter'), findsNothing);
    await tester.tap(find.text('Play'));
    await tester.pumpAndSettle();
    expect(played, 1);
  });
}

void _noop() {}
