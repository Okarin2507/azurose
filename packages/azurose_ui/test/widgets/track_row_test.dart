/// TrackRow: content, playing and selected states, keyboard actions (WP5.0).
library;

import 'dart:io';
import 'dart:ui' show PointerDeviceKind;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter/gestures.dart' show kSecondaryMouseButton;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host(Widget child) => MaterialApp(
  home: Scaffold(body: SizedBox(width: 700, child: child)),
);

TrackRow _row({
  bool isPlaying = false,
  bool isSelected = false,
  FocusNode? focusNode,
  VoidCallback? onPlay,
  VoidCallback? onPlayNext,
  VoidCallback? onAddToQueue,
  VoidCallback? onToggleSelected,
  Widget? menu,
  ActionMenuController? menuController,
}) => TrackRow(
  title: 'First Light',
  subtitle: 'The Lanterns',
  number: 1,
  durationLabel: '3:52',
  isPlaying: isPlaying,
  isSelected: isSelected,
  playingSemanticLabel: 'Playing',
  focusNode: focusNode,
  onPlay: onPlay,
  onPlayNext: onPlayNext,
  onAddToQueue: onAddToQueue,
  onToggleSelected: onToggleSelected,
  menu: menu,
  menuController: menuController,
);

List<UiMenuSection> _menuSections() => <UiMenuSection>[
  UiMenuSection(
    actions: <UiMenuAction>[
      UiMenuAction(label: 'Menu action', onSelected: () {}),
    ],
  ),
];

void main() {
  testWidgets('cover decode extent is 40 and hover waits for scroll end', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<bool> scrolling = ValueNotifier<bool>(true);
    addTearDown(scrolling.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: ScrollGlideScope(
          scrolling: scrolling,
          child: Scaffold(
            body: SizedBox(
              width: 700,
              child: TrackRow(
                title: 'First Light',
                subtitle: 'The Lanterns',
                number: 1,
                coverPath:
                    '${Directory.systemTemp.path}/azurose-missing-row.png',
                menu: const SizedBox(key: Key('row-menu'), width: 24),
                actions: const <Widget>[
                  SizedBox(key: Key('hover-action'), width: 24),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    expect(tester.widget<CoverImage>(find.byType(CoverImage)).decodeExtent, 40);
    expect(find.byKey(const Key('hover-action')), findsNothing);

    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(ListTile)));
    await tester.pump();
    expect(find.byKey(const Key('hover-action')), findsNothing);

    await mouse.moveTo(const Offset(10, 590));
    await tester.pump();
    scrolling.value = false;
    await mouse.moveTo(tester.getCenter(find.byType(ListTile)));
    await tester.pump();
    expect(find.byKey(const Key('hover-action')), findsOneWidget);
  });

  testWidgets('playing title weight is w600 and subtitle/duration are muted', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(_host(_row(isPlaying: true)));
    final ColorScheme scheme = Theme.of(tester.element(find.byType(TrackRow)))
        .colorScheme;
    final Text title = tester.widget<Text>(find.text('First Light'));
    expect(title.style?.fontWeight, FontWeight.w600);
    expect(title.style?.color, scheme.primary);
    final Text subtitle = tester.widget<Text>(find.text('The Lanterns'));
    expect(subtitle.style?.color, scheme.onSurfaceVariant);
    final Text duration = tester.widget<Text>(find.text('3:52'));
    expect(duration.style?.color, scheme.onSurfaceVariant);
  });

  testWidgets('shows number, title, artist, duration and the menu', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(_row(menu: const Icon(AzuroseIcons.moreVert))),
    );

    expect(find.text('1'), findsOneWidget);
    expect(find.text('First Light'), findsOneWidget);
    expect(find.text('The Lanterns'), findsOneWidget);
    expect(find.text('3:52'), findsOneWidget);
    expect(find.byIcon(AzuroseIcons.moreVert), findsOneWidget);
  });

  testWidgets('the playing row shows the equalizer and the primary role', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(_host(_row(isPlaying: true)));
    final Icon equalizer = tester.widget<Icon>(
      find.byIcon(AzuroseIcons.equalizer),
    );
    expect(equalizer.fill, 1, reason: 'the clean filled 3-bar equalizer');
    expect(equalizer.semanticLabel, 'Playing');
    expect(
      equalizer.color,
      Theme.of(tester.element(find.byType(TrackRow))).colorScheme.primary,
    );
    final ListTile tile = tester.widget<ListTile>(find.byType(ListTile));
    expect(tile.selected, isFalse);
  });

  testWidgets('the selected row uses ListTile.selected', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(_host(_row(isSelected: true)));
    final ListTile tile = tester.widget<ListTile>(find.byType(ListTile));
    expect(tile.selected, isTrue);
  });

  testWidgets('keyboard: Enter, Ctrl+Enter, Shift+Enter and Space', (
    WidgetTester tester,
  ) async {
    final FocusNode focus = FocusNode();
    addTearDown(focus.dispose);
    int played = 0;
    int next = 0;
    int queued = 0;
    int selected = 0;
    await tester.pumpWidget(
      _host(
        _row(
          focusNode: focus,
          onPlay: () => played++,
          onPlayNext: () => next++,
          onAddToQueue: () => queued++,
          onToggleSelected: () => selected++,
        ),
      ),
    );
    focus.requestFocus();
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    expect(played, 1);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    expect(next, 1);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    expect(queued, 1);
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    expect(selected, 1);
  });

  testWidgets('Enter on the focused row menu opens it, not the row', (
    WidgetTester tester,
  ) async {
    final ActionMenuController menuController = ActionMenuController();
    int played = 0;
    int selected = 0;
    await tester.pumpWidget(
      _host(
        _row(
          onPlay: () => played++,
          onToggleSelected: () => selected++,
          menuController: menuController,
          menu: ActionMenuButton(
            controller: menuController,
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    final FocusNode menuFocus = Focus.of(
      tester.element(find.byIcon(AzuroseIcons.moreVert)),
    );
    menuFocus.requestFocus();
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(find.text('Menu action'), findsOneWidget);
    expect(played, 0);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    menuFocus.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pumpAndSettle();
    expect(selected, 0);
  });

  testWidgets('right-click opens the row menu', (WidgetTester tester) async {
    final ActionMenuController menuController = ActionMenuController();
    await tester.pumpWidget(
      _host(
        _row(
          menuController: menuController,
          menu: ActionMenuButton(
            controller: menuController,
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );

    await tester.tapAt(
      tester.getCenter(find.byType(ListTile)),
      buttons: kSecondaryMouseButton,
      kind: PointerDeviceKind.mouse,
    );
    await tester.pumpAndSettle();
    expect(find.text('Menu action'), findsOneWidget);
  });

  testWidgets('long-press opens the menu when selection is not active', (
    WidgetTester tester,
  ) async {
    final ActionMenuController menuController = ActionMenuController();
    await tester.pumpWidget(
      _host(
        _row(
          menuController: menuController,
          menu: ActionMenuButton(
            controller: menuController,
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    await tester.longPress(find.byType(ListTile));
    await tester.pumpAndSettle();
    expect(find.text('Menu action'), findsOneWidget);
  });

  testWidgets('a tap and a long-press reach the row callbacks', (
    WidgetTester tester,
  ) async {
    int played = 0;
    int selected = 0;
    await tester.pumpWidget(
      _host(_row(onPlay: () => played++, onToggleSelected: () => selected++)),
    );
    await tester.tap(find.text('First Light'));
    expect(played, 0); // onTap is the feature's callback, not onPlay
    await tester.longPress(find.text('First Light'));
    expect(selected, 1);
  });
}
