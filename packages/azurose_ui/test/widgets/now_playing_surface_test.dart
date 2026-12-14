/// NowPlayingSurface: the shared block and its tick-only progress (WP5.0).
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('a position tick rebuilds only the progress line', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<double> position = ValueNotifier<double>(10);
    addTearDown(position.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SizedBox(
            width: 400,
            height: 64,
            child: NowPlayingSurface(
              layout: NowPlayingLayout.mini,
              title: 'First Light',
              artist: 'The Lanterns',
              position: position,
              durationS: 40,
            ),
          ),
        ),
      ),
    );

    expect(find.text('First Light'), findsOneWidget);
    expect(find.text('The Lanterns'), findsOneWidget);
    expect(
      tester
          .widget<LinearProgressIndicator>(find.byType(LinearProgressIndicator))
          .value,
      0.25,
    );
    final Element title = tester.element(find.text('First Light'));

    position.value = 20;
    await tester.pump();

    expect(
      tester
          .widget<LinearProgressIndicator>(find.byType(LinearProgressIndicator))
          .value,
      0.5,
    );
    expect(identical(tester.element(find.text('First Light')), title), isTrue);
  });

  testWidgets('the full layout shows the large cover and the title block', (
    WidgetTester tester,
  ) async {
    int opened = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: NowPlayingSurface(
            layout: NowPlayingLayout.full,
            title: 'First Light',
            artist: 'The Lanterns',
            coverLetter: 'Afterglow',
            onTap: () => opened++,
          ),
        ),
      ),
    );

    expect(find.text('First Light'), findsOneWidget);
    expect(find.text('The Lanterns'), findsOneWidget);
    expect(find.text('A'), findsOneWidget);
    await tester.tap(find.text('First Light'));
    expect(opened, 1);
  });

  testWidgets('the mini progress spans the trailing controls too', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<double> position = ValueNotifier<double>(1);
    addTearDown(position.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SizedBox(
            width: 400,
            height: 64,
            child: NowPlayingSurface(
              layout: NowPlayingLayout.mini,
              title: 'First Light',
              position: position,
              durationS: 10,
              trailing: const <Widget>[SizedBox(width: 100)],
            ),
          ),
        ),
      ),
    );

    expect(tester.getSize(find.byType(LinearProgressIndicator)).width, 400);
  });

  testWidgets('the full layout uses the position it is given', (
    WidgetTester tester,
  ) async {
    final ValueNotifier<double> position = ValueNotifier<double>(5);
    addTearDown(position.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: NowPlayingSurface(
            layout: NowPlayingLayout.full,
            title: 'First Light',
            position: position,
            durationS: 10,
          ),
        ),
      ),
    );
    expect(find.byType(LinearProgressIndicator), findsOneWidget);
  });

  testWidgets('the bar title wraps to two lines and tooltips in full', (
    WidgetTester tester,
  ) async {
    const String longTitle =
        '夜の走り書き — a very long Vietnamese title カラオケ phiên bản đầy đủ';
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: SizedBox(
            width: 160,
            child: NowPlayingSurface(title: longTitle, artist: 'The Lanterns'),
          ),
        ),
      ),
    );

    final Text title = tester.widget<Text>(find.text(longTitle));
    expect(title.maxLines, 2);
    expect(title.overflow, TextOverflow.ellipsis);
    expect(title.style?.height, 1.2);
    expect(find.byTooltip(longTitle), findsOneWidget);
  });

  testWidgets('the bar layout has no progress line', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(body: NowPlayingSurface(title: 'First Light')),
      ),
    );
    expect(find.byType(LinearProgressIndicator), findsNothing);
  });
}
