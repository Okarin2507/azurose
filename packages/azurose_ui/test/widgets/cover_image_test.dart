/// CoverImage: placeholder, letter tile and display-sized decoding (WP5.0).
library;

import 'dart:io';

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host(Widget child, {double dpr = 1}) => MediaQuery(
  data: MediaQueryData(devicePixelRatio: dpr),
  child: Directionality(
    textDirection: TextDirection.ltr,
    child: Theme(
      data: ThemeData(),
      child: Center(child: child),
    ),
  ),
);

void main() {
  testWidgets('a cover-less album shows the placeholder glyph', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _host(const SizedBox(width: 100, height: 100, child: CoverImage())),
    );

    expect(find.byIcon(AzuroseIcons.album), findsOneWidget);
    expect(find.byType(Image), findsNothing);
  });

  testWidgets('a missing cover falls back to the letter tile', (
    WidgetTester tester,
  ) async {
    final File missing = File(
      '${Directory.systemTemp.path}/azurose-wp50-missing.png',
    );
    await tester.pumpWidget(
      _host(
        SizedBox(
          width: 100,
          height: 100,
          child: CoverImage(path: missing.path, letter: 'Afterglow'),
        ),
      ),
    );
    await tester.runAsync(() async {
      await Future<void>.delayed(const Duration(milliseconds: 50));
    });
    await tester.pumpAndSettle();

    expect(find.text('A'), findsOneWidget);
  });

  testWidgets('decoding uses the laid-out size times the device pixel ratio', (
    WidgetTester tester,
  ) async {
    final File missing = File(
      '${Directory.systemTemp.path}/azurose-wp50-missing-2.png',
    );
    await tester.pumpWidget(
      _host(
        SizedBox(width: 100, height: 80, child: CoverImage(path: missing.path)),
        dpr: 2,
      ),
    );
    await tester.pump();

    final Image image = tester.widget<Image>(find.byType(Image));
    final ResizeImage provider = image.image as ResizeImage;
    // One edge, rounded up to the next bucket; BoxFit.cover keeps the aspect.
    expect(provider.width, 256);
    expect(provider.height, isNull);
    expect(image.fit, BoxFit.cover);
    expect(image.gaplessPlayback, isTrue);
  });

  testWidgets('decodeExtent skips LayoutBuilder and uses extent × DPR', (
    WidgetTester tester,
  ) async {
    final File missing = File(
      '${Directory.systemTemp.path}/azurose-wp50-missing-3.png',
    );
    await tester.pumpWidget(
      _host(
        SizedBox(
          width: 100,
          height: 100,
          child: CoverImage(path: missing.path, decodeExtent: 90),
        ),
        dpr: 2,
      ),
    );
    await tester.pump();

    expect(find.byType(LayoutBuilder), findsNothing);
    final Image image = tester.widget<Image>(find.byType(Image));
    final ResizeImage provider = image.image as ResizeImage;
    expect(provider.width, 256);
    expect(image.gaplessPlayback, isTrue);
  });

  testWidgets('snap margin keeps 257 px desktop tiles in the 256 bucket', (
    WidgetTester tester,
  ) async {
    final File missing = File(
      '${Directory.systemTemp.path}/azurose-wp50-missing-4.png',
    );
    await tester.pumpWidget(
      _host(
        SizedBox(
          width: 258,
          height: 258,
          child: CoverImage(path: missing.path, decodeExtent: 257.14),
        ),
        dpr: 1,
      ),
    );
    await tester.pump();

    final Image image = tester.widget<Image>(find.byType(Image));
    final ResizeImage provider = image.image as ResizeImage;
    expect(provider.width, 256);
  });

  testWidgets('a semantic label turns the cover into one image node', (
    WidgetTester tester,
  ) async {
    final SemanticsHandle handle = tester.ensureSemantics();
    await tester.pumpWidget(
      _host(
        const SizedBox(
          width: 100,
          height: 100,
          child: CoverImage(semanticLabel: 'Afterglow cover'),
        ),
      ),
    );

    expect(find.bySemanticsLabel('Afterglow cover'), findsOneWidget);
    handle.dispose();
  });
}
