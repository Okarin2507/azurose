/// SkeletonBox (WP5.19a): a pulsing tonal placeholder that goes static
/// when animations are disabled.
library;

import 'package:azurose/core/util/skeleton_box.dart';
import 'package:azurose_ui/theme/build_theme.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host({bool disableAnimations = false}) {
  return MaterialApp(
    theme: buildTheme(
      seed: const Color(0xFF0066CC),
      brightness: Brightness.light,
    ),
    home: MediaQuery(
      data: MediaQueryData(
        size: const Size(800, 600),
        disableAnimations: disableAnimations,
      ),
      child: const SkeletonBox(width: 120, height: 40),
    ),
  );
}

void main() {
  testWidgets('pulses between tonal surfaces when animations are enabled', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(_host());
    expect(find.byType(SkeletonBox), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(SkeletonBox),
        matching: find.byType(AnimatedBuilder),
      ),
      findsOneWidget,
    );

    // The pulse rebuilds the box colour as it advances.
    await tester.pump(const Duration(milliseconds: 700));
    expect(tester.takeException(), isNull);
  });

  testWidgets('is a static tonal box when animations are disabled', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(_host(disableAnimations: true));

    expect(find.byType(SkeletonBox), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(SkeletonBox),
        matching: find.byType(AnimatedBuilder),
      ),
      findsNothing,
    );
    final Container box = tester.widget(
      find.descendant(
        of: find.byType(SkeletonBox),
        matching: find.byType(Container),
      ),
    );
    final BoxDecoration decoration = box.decoration! as BoxDecoration;
    final ColorScheme scheme = Theme.of(
      tester.element(find.byType(SkeletonBox)),
    ).colorScheme;
    expect(decoration.color, scheme.surfaceContainerHighest);
  });
}
