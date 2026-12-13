/// TrackRow: content, playing and selected states, keyboard actions (WP5.0).
library;

import 'package:azurose_ui/azurose_ui.dart';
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
);

void main() {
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
    expect(equalizer.semanticLabel, 'Playing');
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
