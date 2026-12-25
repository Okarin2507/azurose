/// AlbumCard: content, both actions, hover and keyboard activation (WP5.0).
library;

import 'dart:ui' show PointerDeviceKind;

import 'package:azurose_ui/azurose_ui.dart';

import 'package:flutter/gestures.dart' show kSecondaryMouseButton;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host(Widget child) => MaterialApp(
  home: Scaffold(
    body: Center(child: SizedBox(width: 240, height: 320, child: child)),
  ),
);

List<UiMenuSection> _menuSections() => <UiMenuSection>[
  UiMenuSection(
    actions: <UiMenuAction>[
      UiMenuAction(label: 'Menu action', onSelected: () {}),
    ],
  ),
];

void main() {
  testWidgets('hover play button is mounted only while actions show', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          letter: 'Afterglow',
          playTooltip: 'Play',
          onPlay: () {},
          menu: ActionMenuButton(
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    expect(find.byIcon(AzuroseIcons.playArrow), findsNothing);
    expect(find.byIcon(AzuroseIcons.moreVert), findsNothing);

    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(AlbumCard)));
    await tester.pump();
    expect(find.byIcon(AzuroseIcons.playArrow), findsOneWidget);
    expect(find.byIcon(AzuroseIcons.moreVert), findsOneWidget);

    await mouse.moveTo(const Offset(1, 1));
    await tester.pump();
    expect(find.byIcon(AzuroseIcons.playArrow), findsNothing);
    expect(find.byIcon(AzuroseIcons.moreVert), findsNothing);
  });

  testWidgets('uses surfaceContainerLow and forwards coverDecodeExtent', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(
        const AlbumCard(
          title: 'Afterglow',
          letter: 'Afterglow',
          coverDecodeExtent: 80,
        ),
      ),
    );
    final ColorScheme scheme = Theme.of(tester.element(find.byType(AlbumCard)))
        .colorScheme;
    final Card card = tester.widget<Card>(find.byType(Card));
    expect(card.color, scheme.surfaceContainerLow);
    expect(tester.widget<CoverImage>(find.byType(CoverImage)).decodeExtent, 80);
  });

  testWidgets('hover is ignored while an ancestor scrollable is scrolling', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<bool> scrolling = ValueNotifier<bool>(true);
    addTearDown(scrolling.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: ScrollGlideScope(
          scrolling: scrolling,
          child: Scaffold(
            body: Center(
              child: SizedBox(
                width: 240,
                height: 320,
                child: AlbumCard(
                  title: 'Afterglow',
                  letter: 'Afterglow',
                  playTooltip: 'Play',
                  onPlay: () {},
                ),
              ),
            ),
          ),
        ),
      ),
    );
    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(AlbumCard)));
    await tester.pump();
    expect(find.byIcon(AzuroseIcons.playArrow), findsNothing);

    await mouse.moveTo(const Offset(1, 1));
    await tester.pump();
    scrolling.value = false;
    await mouse.moveTo(tester.getCenter(find.byType(AlbumCard)));
    await tester.pump();
    expect(find.byIcon(AzuroseIcons.playArrow), findsOneWidget);
  });

  testWidgets('shows the album, artist line and the quality data label', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(
        const AlbumCard(
          title: 'Afterglow',
          subtitle: 'The Lanterns · 2021',
          quality: 'FLAC / 24BIT / 96KHZ',
          letter: 'Afterglow',
        ),
      ),
    );

    expect(find.text('Afterglow'), findsOneWidget);
    expect(find.text('The Lanterns · 2021'), findsOneWidget);
    expect(find.text('FLAC / 24BIT / 96KHZ'), findsOneWidget);
  });

  testWidgets('a click opens the album; the play button plays it', (
    WidgetTester tester,
  ) async {
    int opened = 0;
    int played = 0;
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          letter: 'Afterglow',
          playTooltip: 'Play',
          onOpen: () => opened++,
          onPlay: () => played++,
        ),
      ),
    );

    await tester.tap(find.text('Afterglow'));
    expect(opened, 1);
    expect(played, 0);

    // The play affordance appears on hover (UX_SPEC §4.2).
    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(AlbumCard)));
    await tester.pump();
    await tester.tap(find.byIcon(AzuroseIcons.playArrow));
    expect(played, 1);
    expect(opened, 1);
  });

  testWidgets('Enter plays and Alt+Enter opens the focused card', (
    WidgetTester tester,
  ) async {
    final FocusNode focus = FocusNode();
    addTearDown(focus.dispose);
    int opened = 0;
    int played = 0;
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          focusNode: focus,
          onOpen: () => opened++,
          onPlay: () => played++,
        ),
      ),
    );
    focus.requestFocus();
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    expect(played, 1);
    expect(opened, 0);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    expect(opened, 1);
  });

  testWidgets('Enter on the focused menu button opens it, not the album', (
    WidgetTester tester,
  ) async {
    final ActionMenuController menuController = ActionMenuController();
    final FocusNode cardFocus = FocusNode();
    addTearDown(cardFocus.dispose);
    int played = 0;
    int selected = 0;
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          letter: 'Afterglow',
          focusNode: cardFocus,
          onPlay: () => played++,
          onSelectionChanged: (bool value) => selected++,
          menuController: menuController,
          menu: ActionMenuButton(
            controller: menuController,
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    // Focus the card first: its menu is visible on focus and only then is the
    // button focusable (the hidden state deliberately excludes focus).
    cardFocus.requestFocus();
    await tester.pump();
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
    cardFocus.requestFocus();
    await tester.pump();
    menuFocus.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pumpAndSettle();
    expect(selected, 0);
  });

  testWidgets('right-click and the Menu key open the card menu', (
    WidgetTester tester,
  ) async {
    final ActionMenuController menuController = ActionMenuController();
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          letter: 'Afterglow',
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
      tester.getCenter(find.byType(AlbumCard)),
      buttons: kSecondaryMouseButton,
      kind: PointerDeviceKind.mouse,
    );
    await tester.pumpAndSettle();
    expect(find.text('Menu action'), findsOneWidget);
  });

  testWidgets('the Menu key opens the card menu when the card has focus', (
    WidgetTester tester,
  ) async {
    final ActionMenuController menuController = ActionMenuController();
    final FocusNode cardFocus = FocusNode();
    addTearDown(cardFocus.dispose);
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          focusNode: cardFocus,
          menuController: menuController,
          menu: ActionMenuButton(
            controller: menuController,
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    cardFocus.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.contextMenu);
    await tester.pumpAndSettle();
    expect(find.text('Menu action'), findsOneWidget);
  });

  testWidgets(
    'external focusNode returning ignored falls through to defaults',
    (WidgetTester tester) async {
      final FocusNode cardFocus = FocusNode();
      cardFocus.onKeyEvent = (FocusNode _, KeyEvent _) =>
          KeyEventResult.ignored;
      addTearDown(cardFocus.dispose);
      int played = 0;
      int opened = 0;
      int selected = 0;
      await tester.pumpWidget(
        _host(
          AlbumCard(
            title: 'Afterglow',
            focusNode: cardFocus,
            onPlay: () => played++,
            onOpen: () => opened++,
            onSelectionChanged: (bool _) => selected++,
          ),
        ),
      );
      cardFocus.requestFocus();
      await tester.pump();

      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      expect(played, 1);

      await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
      expect(opened, 1);

      await tester.sendKeyEvent(LogicalKeyboardKey.space);
      expect(selected, 1);
    },
  );

  testWidgets('contextMenu mounts and opens an initially unmounted menu', (
    WidgetTester tester,
  ) async {
    final ActionMenuController menuController = ActionMenuController();
    final FocusNode cardFocus = FocusNode();
    addTearDown(cardFocus.dispose);
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          focusNode: cardFocus,
          menuController: menuController,
          menu: ActionMenuButton(
            controller: menuController,
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    expect(find.byIcon(AzuroseIcons.moreVert), findsNothing);
    cardFocus.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.contextMenu);
    await tester.pumpAndSettle();
    expect(find.text('Menu action'), findsOneWidget);
  });

  testWidgets('long-press opens the menu when selection is not active', (
    WidgetTester tester,
  ) async {
    final ActionMenuController menuController = ActionMenuController();
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          menuController: menuController,
          menu: ActionMenuButton(
            controller: menuController,
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );

    await tester.longPress(find.byType(AlbumCard));
    await tester.pumpAndSettle();
    expect(find.text('Menu action'), findsOneWidget);
  });

  testWidgets('selection shows the official checkbox and toggles', (
    WidgetTester tester,
  ) async {
    bool? next;
    await tester.pumpWidget(
      _host(
        AlbumCard(
          title: 'Afterglow',
          selectionMode: true,
          selected: false,
          onSelectionChanged: (bool value) => next = value,
        ),
      ),
    );

    expect(find.byType(Checkbox), findsOneWidget);
    await tester.tap(find.byType(Checkbox));
    expect(next, isTrue);
  });

  testWidgets('cover stays top-aligned without subtitle or quality', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(
        const AlbumCard(
          title: 'Minimal',
          coverOverride: ColoredBox(
            key: ValueKey<String>('cover'),
            color: Color(0xFF336699),
          ),
        ),
      ),
    );
    final double cardTop = tester.getTopLeft(find.byType(AlbumCard)).dy;
    final double coverTop = tester
        .getTopLeft(find.byKey(const ValueKey<String>('cover')))
        .dy;
    expect(coverTop - cardTop, lessThanOrEqualTo(6));
  });

  testWidgets('titleMaxLines reserves 2 lines and meta shows below subtitle', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(
        const AlbumCard(
          title: 'A very long album title that wraps',
          subtitle: 'The Lanterns',
          meta: '2026 · 12 tracks',
          titleMaxLines: 2,
          letter: 'A',
        ),
      ),
    );
    expect(find.text('The Lanterns'), findsOneWidget);
    expect(find.text('2026 · 12 tracks'), findsOneWidget);
    final Text title = tester.widget<Text>(
      find.text('A very long album title that wraps'),
    );
    expect(title.maxLines, 2);
    expect(
      tester.getSize(find.text('A very long album title that wraps')).height,
      greaterThan(30),
    );
  });

  testWidgets('meta replaces the quality line when both caption slots exist', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(
        const AlbumCard(
          title: 'Afterglow',
          subtitle: 'Artist',
          meta: '2024 · 8 tracks',
          quality: 'FLAC / 24BIT / 96KHZ',
          letter: 'Afterglow',
        ),
      ),
    );
    expect(find.text('2024 · 8 tracks'), findsOneWidget);
    expect(find.text('FLAC / 24BIT / 96KHZ'), findsNothing);
  });

  testWidgets('selected card takes the primary border and title tint', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(
        const AlbumCard(
          title: 'Afterglow',
          subtitle: 'Artist',
          meta: '2024 · 8 tracks',
          titleMaxLines: 2,
          selectionMode: true,
          selected: true,
          letter: 'Afterglow',
        ),
      ),
    );
    final ColorScheme scheme = Theme.of(tester.element(find.byType(AlbumCard)))
        .colorScheme;
    final Card card = tester.widget<Card>(find.byType(Card));
    final RoundedRectangleBorder shape = card.shape! as RoundedRectangleBorder;
    expect(shape.side.color, scheme.primary);
    expect(shape.side.width, 2);
    final Text title = tester.widget<Text>(find.text('Afterglow'));
    expect(title.style?.color, scheme.primary);
    expect(find.byType(Checkbox), findsOneWidget);
  });
}
