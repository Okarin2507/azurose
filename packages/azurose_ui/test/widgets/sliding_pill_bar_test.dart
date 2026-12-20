/// SlidingPillBar: the expressive pill glides between tabs, fades out when
/// nothing is active and snaps instantly when animations are disabled.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host({
  required ValueNotifier<int?> active,
  bool disableAnimations = false,
}) => MaterialApp(
  theme: buildTheme(seed: const Color(0xFF6750A4), brightness: Brightness.light),
  builder: (BuildContext context, Widget? child) => MediaQuery(
    data: MediaQuery.of(
      context,
    ).copyWith(disableAnimations: disableAnimations),
    child: child!,
  ),
  home: Scaffold(
    body: Center(
      child: ValueListenableBuilder<int?>(
        valueListenable: active,
        builder: (BuildContext context, int? value, Widget? _) => SlidingPillBar(
          activeIndex: value,
          items: <SlidingPillItem>[
            SlidingPillItem(label: 'Albums', onTap: () => active.value = 0),
            SlidingPillItem(label: 'Tracks', onTap: () => active.value = 1),
            SlidingPillItem(label: 'Artists', onTap: () => active.value = 2),
          ],
        ),
      ),
    ),
  ),
);

Rect _tabRect(WidgetTester tester, String label) => tester.getRect(
  find.ancestor(of: find.text(label), matching: find.byType(TextButton)),
);

void main() {
  testWidgets('the pill sits behind the active tab and glides to a new one', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<int?> active = ValueNotifier<int?>(0);
    addTearDown(active.dispose);
    await tester.pumpWidget(_host(active: active));
    await tester.pumpAndSettle();

    final Rect albums = _tabRect(tester, 'Albums');
    final Rect initialPill = tester.getRect(
      find.byKey(SlidingPillBar.pillKey),
    );
    expect(initialPill.left, closeTo(albums.left, 0.5));
    expect(initialPill.width, closeTo(albums.width, 0.5));
    final ColorScheme scheme = Theme.of(
      tester.element(find.byType(SlidingPillBar)),
    ).colorScheme;
    final DecoratedBox pillBox = tester.widget<DecoratedBox>(
      find.descendant(
        of: find.byKey(SlidingPillBar.pillKey),
        matching: find.byType(DecoratedBox),
      ),
    );
    final ShapeDecoration decoration =
        pillBox.decoration as ShapeDecoration;
    expect(decoration.color, scheme.secondaryContainer);
    expect(decoration.shape, isA<StadiumBorder>());

    final Rect tracks = _tabRect(tester, 'Tracks');
    expect(tracks.left, greaterThan(albums.left));
    await tester.tap(find.text('Tracks'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 16));
    await tester.pump(const Duration(milliseconds: 60));
    final Rect midPill = tester.getRect(find.byKey(SlidingPillBar.pillKey));
    expect(midPill.left, greaterThan(albums.left));
    expect(midPill.left, lessThan(tracks.left));

    await tester.pumpAndSettle();
    final Rect finalPill = tester.getRect(find.byKey(SlidingPillBar.pillKey));
    expect(finalPill.left, closeTo(tracks.left, 0.5));
    expect(finalPill.width, closeTo(tracks.width, 0.5));
  });

  testWidgets('the pill fades and scales away when activeIndex is null', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<int?> active = ValueNotifier<int?>(1);
    addTearDown(active.dispose);
    await tester.pumpWidget(_host(active: active));
    await tester.pumpAndSettle();
    expect(find.byKey(SlidingPillBar.pillKey), findsOneWidget);

    active.value = null;
    await tester.pumpAndSettle();
    expect(find.byKey(SlidingPillBar.pillKey), findsNothing);

    active.value = 2;
    await tester.pumpAndSettle();
    final Rect artists = _tabRect(tester, 'Artists');
    final Rect pill = tester.getRect(find.byKey(SlidingPillBar.pillKey));
    expect(pill.left, closeTo(artists.left, 0.5));
  });

  testWidgets('disableAnimations snaps the pill with no active transition', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<int?> active = ValueNotifier<int?>(0);
    addTearDown(active.dispose);
    await tester.pumpWidget(_host(active: active, disableAnimations: true));
    await tester.pumpAndSettle();
    final Rect albums = _tabRect(tester, 'Albums');
    expect(
      tester.getRect(find.byKey(SlidingPillBar.pillKey)).left,
      closeTo(albums.left, 0.5),
    );

    final Rect tracks = _tabRect(tester, 'Tracks');
    active.value = 1;
    await tester.pump();
    final Rect snapped = tester.getRect(find.byKey(SlidingPillBar.pillKey));
    expect(snapped.left, closeTo(tracks.left, 0.5));
    await tester.pump(const Duration(milliseconds: 100));
    expect(
      tester.getRect(find.byKey(SlidingPillBar.pillKey)).left,
      closeTo(snapped.left, 0.01),
      reason: 'no spring is running while animations are disabled',
    );

    active.value = null;
    await tester.pump();
    expect(find.byKey(SlidingPillBar.pillKey), findsNothing);
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.byKey(SlidingPillBar.pillKey), findsNothing);
  });
}
