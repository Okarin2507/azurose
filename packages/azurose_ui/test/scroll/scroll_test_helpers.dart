import 'package:flutter_test/flutter_test.dart';

/// Pumps 16 ms frames until [condition] is true or [frames] are exhausted.
Future<void> pumpUntil(
  WidgetTester tester,
  bool Function() condition, {
  int frames = 120,
}) async {
  for (int i = 0; i < frames && !condition(); i++) {
    await tester.pump(const Duration(milliseconds: 16));
  }
}
