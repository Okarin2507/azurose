import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  const Color seed = Color(0xFF4C7EFF);

  Widget wrap(Widget child, {bool disableAnimations = false}) => MediaQuery(
    data: MediaQueryData(
      size: const Size(800, 600),
      disableAnimations: disableAnimations,
    ),
    child: MaterialApp(
      theme: buildTheme(seed: seed, brightness: Brightness.dark),
      home: Scaffold(body: Center(child: child)),
    ),
  );

  testWidgets('AzuroseAnimatedPresence mounts and unmounts cleanly', (
    WidgetTester tester,
  ) async {
    Widget buildHarness({required bool visible}) => wrap(
      AzuroseAnimatedPresence(
        visible: visible,
        fast: true,
        builder: (BuildContext context, double t, Widget child) =>
            Opacity(opacity: t, child: child),
        child: const Text('Floating banner'),
      ),
    );

    await tester.pumpWidget(buildHarness(visible: false));
    expect(find.text('Floating banner'), findsNothing);

    await tester.pumpWidget(buildHarness(visible: true));
    await tester.pumpAndSettle();
    expect(find.text('Floating banner'), findsOneWidget);

    await tester.pumpWidget(buildHarness(visible: false));
    await tester.pumpAndSettle();
    expect(find.text('Floating banner'), findsNothing);
  });

  testWidgets('AzuroseAnimatedPresence snaps when disableAnimations is true', (
    WidgetTester tester,
  ) async {
    Widget buildHarness({required bool visible}) => wrap(
      AzuroseAnimatedPresence(
        visible: visible,
        animateInitial: true,
        builder: (BuildContext context, double t, Widget child) =>
            Opacity(opacity: t, child: child),
        child: const Text('Snap content'),
      ),
      disableAnimations: true,
    );

    await tester.pumpWidget(buildHarness(visible: true));
    expect(find.text('Snap content'), findsOneWidget);

    await tester.pumpWidget(buildHarness(visible: false));
    expect(find.text('Snap content'), findsNothing);
  });

  testWidgets('AzuroseMotion resolves reduced-motion durations', (
    WidgetTester tester,
  ) async {
    late Duration normalDuration;
    late Duration reducedDuration;
    late AnimationStyle? reducedDialogStyle;
    late AnimationStyle? normalDialogStyle;

    await tester.pumpWidget(
      wrap(
        Builder(
          builder: (BuildContext context) {
            final AzuroseMotion motion = AzuroseMotion.of(context);
            normalDuration = motion.resolveDuration(
              context,
              motion.mediumDuration,
            );
            normalDialogStyle = azuroseDialogAnimationStyle(context);
            return const SizedBox.shrink();
          },
        ),
        disableAnimations: false,
      ),
    );

    await tester.pumpWidget(
      wrap(
        Builder(
          builder: (BuildContext context) {
            final AzuroseMotion motion = AzuroseMotion.of(context);
            reducedDuration = motion.resolveDuration(
              context,
              motion.mediumDuration,
            );
            reducedDialogStyle = azuroseDialogAnimationStyle(context);
            return const SizedBox.shrink();
          },
        ),
        disableAnimations: true,
      ),
    );

    expect(normalDuration, greaterThan(Duration.zero));
    expect(normalDialogStyle, isNull);
    expect(reducedDuration, Duration.zero);
    expect(reducedDialogStyle?.duration, Duration.zero);
    expect(reducedDialogStyle?.reverseDuration, Duration.zero);
  });
}
