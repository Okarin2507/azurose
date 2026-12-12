import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('maps the Material 3 width breakpoints', () {
    expect(WindowSizeClass.fromWidth(0), WindowSizeClass.compact);
    expect(WindowSizeClass.fromWidth(599), WindowSizeClass.compact);
    expect(WindowSizeClass.fromWidth(600), WindowSizeClass.medium);
    expect(WindowSizeClass.fromWidth(839), WindowSizeClass.medium);
    expect(WindowSizeClass.fromWidth(840), WindowSizeClass.expanded);
    expect(WindowSizeClass.fromWidth(1199), WindowSizeClass.expanded);
    expect(WindowSizeClass.fromWidth(1200), WindowSizeClass.large);
    expect(WindowSizeClass.fromWidth(1599), WindowSizeClass.large);
    expect(WindowSizeClass.fromWidth(1600), WindowSizeClass.extraLarge);
    expect(WindowSizeClass.fromWidth(3840), WindowSizeClass.extraLarge);
  });

  test('picks the navigation component of the §3.6 layout table', () {
    expect(WindowSizeClass.compact.navigation, AdaptiveNavigation.bar);
    expect(WindowSizeClass.medium.navigation, AdaptiveNavigation.rail);
    expect(
      WindowSizeClass.expanded.navigation,
      AdaptiveNavigation.railWithLabels,
    );
    expect(WindowSizeClass.large.navigation, AdaptiveNavigation.drawer);
    expect(WindowSizeClass.extraLarge.navigation, AdaptiveNavigation.drawer);
  });
}
