/// Widget tests for [AzuroseLinearProgress] and [AzuroseCircularProgress].
library;

import 'dart:ui' show SemanticsRole;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _wrap({required bool disableAnimations, required Widget child}) =>
    MaterialApp(
      home: MediaQuery(
        data: MediaQueryData(disableAnimations: disableAnimations),
        child: Scaffold(body: Center(child: child)),
      ),
    );

void main() {
  testWidgets('disableAnimations freezes indeterminate indicators as spinners', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _wrap(
        disableAnimations: true,
        child: const Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            AzuroseLinearProgress(semanticsLabel: 'Loading library'),
            AzuroseCircularProgress(semanticsLabel: 'Loading track'),
          ],
        ),
      ),
    );
    await tester.pumpAndSettle();

    final LinearProgressIndicator linear = tester.widget(
      find.byType(LinearProgressIndicator),
    );
    final CircularProgressIndicator circular = tester.widget(
      find.byType(CircularProgressIndicator),
    );
    expect(linear.value, 0.35);
    expect(circular.value, 0.7);
    expect(
      tester.getSemantics(find.bySemanticsLabel('Loading library')).role,
      SemanticsRole.loadingSpinner,
    );
    expect(
      tester.getSemantics(find.bySemanticsLabel('Loading track')).role,
      SemanticsRole.loadingSpinner,
    );
  });

  testWidgets('determinate values pass through unchanged', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _wrap(
        disableAnimations: true,
        child: const Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            AzuroseLinearProgress(value: 0.42),
            AzuroseCircularProgress(value: 0.84),
          ],
        ),
      ),
    );

    expect(
      tester.widget<LinearProgressIndicator>(
        find.byType(LinearProgressIndicator),
      ).value,
      0.42,
    );
    expect(
      tester.widget<CircularProgressIndicator>(
        find.byType(CircularProgressIndicator),
      ).value,
      0.84,
    );
  });

  testWidgets('indeterminate indicators stay indeterminate when animated', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      _wrap(
        disableAnimations: false,
        child: const AzuroseLinearProgress(),
      ),
    );
    expect(
      tester.widget<LinearProgressIndicator>(
        find.byType(LinearProgressIndicator),
      ).value,
      isNull,
    );
    expect(tester.binding.hasScheduledFrame, isTrue);
  });
}
