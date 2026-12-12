import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('maps the Material 3 width breakpoints with exclusive bounds', () {
    expect(WindowSizeClass.fromWidth(0), WindowSizeClass.compact);
    expect(WindowSizeClass.fromWidth(599.5), WindowSizeClass.compact);
    expect(WindowSizeClass.fromWidth(599.999), WindowSizeClass.compact);

    expect(WindowSizeClass.fromWidth(600), WindowSizeClass.medium);
    expect(WindowSizeClass.fromWidth(700), WindowSizeClass.medium);
    expect(WindowSizeClass.fromWidth(839.5), WindowSizeClass.medium);

    expect(WindowSizeClass.fromWidth(840), WindowSizeClass.expanded);
    expect(WindowSizeClass.fromWidth(900), WindowSizeClass.expanded);
    expect(WindowSizeClass.fromWidth(1199.5), WindowSizeClass.expanded);

    expect(WindowSizeClass.fromWidth(1200), WindowSizeClass.large);
    expect(WindowSizeClass.fromWidth(1300), WindowSizeClass.large);
    expect(WindowSizeClass.fromWidth(1599.5), WindowSizeClass.large);

    expect(WindowSizeClass.fromWidth(1600), WindowSizeClass.extraLarge);
    expect(WindowSizeClass.fromWidth(3840), WindowSizeClass.extraLarge);
  });

  test('publishes the exclusive upper bound of every class', () {
    expect(WindowSizeClass.compact.maxWidthExclusive, 600);
    expect(WindowSizeClass.medium.maxWidthExclusive, 840);
    expect(WindowSizeClass.expanded.maxWidthExclusive, 1200);
    expect(WindowSizeClass.large.maxWidthExclusive, 1600);
    expect(WindowSizeClass.extraLarge.maxWidthExclusive, double.infinity);
  });

  test('picks the navigation component of UX decision UX-D2', () {
    expect(WindowSizeClass.compact.navigation, AdaptiveNavigation.bar);
    expect(WindowSizeClass.medium.navigation, AdaptiveNavigation.rail);
    expect(
      WindowSizeClass.expanded.navigation,
      AdaptiveNavigation.railWithLabels,
    );
    expect(WindowSizeClass.large.navigation, AdaptiveNavigation.extendedRail);
    expect(
      WindowSizeClass.extraLarge.navigation,
      AdaptiveNavigation.extendedRail,
    );
  });
}
