/// Desktop YouTube Music parity (WP-DESK-3): 24 dp wide header/shelf gutters,
/// crisp `surfaceContainerLow` shelf cards with hover feedback, and the
/// Home / Explore / Library / Search transition both with animations on and
/// with `MediaQuery.disableAnimations` on (compact keeps the 16 dp gutter).
library;

import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_pane_switcher.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_shelf_card.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import 'ytm_test_support.dart';

Finder _searchBar() =>
    find.descendant(of: find.byType(YtmPage), matching: find.byType(SearchBar));

Future<FakeBridge> _pumpDesktopYtm(WidgetTester tester) => pumpYtm(
  tester,
  size: const Size(1920, 1080),
  signedIn: true,
  configure: (FakeBridge bridge) {
    bridge.ytmFeedResult = ytmHomeFeed;
    bridge.ytmExploreResult = ytmExploreFeed;
    bridge.ytmLibraryResult = ytmLibraryFixture;
    bridge.ytmSearchResult = ytmSearchFixture;
  },
);

Key? _bodyKey(WidgetTester tester) => tester
    .widget<KeyedSubtree>(
      find.byWidgetPredicate(
        (Widget w) =>
            w is KeyedSubtree &&
            (w.key is ValueKey<YtmSection> ||
                w.key == const ValueKey<String>('search')),
      ),
    )
    .key;

Finder _sectionSegment(String label) => find.descendant(
  of: find.byWidgetPredicate((Widget w) => w is SegmentedButton),
  matching: find.text(label),
);

void main() {
  testWidgets('wide YTM uses 24 dp gutters and polished shelf cards', (
    WidgetTester tester,
  ) async {
    await _pumpDesktopYtm(tester);

    final Offset pageOrigin = tester.getTopLeft(find.byType(YtmPage));
    final Offset searchTopLeft = tester.getTopLeft(_searchBar());
    expect(
      (searchTopLeft - pageOrigin).dx,
      closeTo(24, 0.5),
      reason: 'wide header uses the 24 dp desktop gutter',
    );
    expect(find.text('YouTube Music'), findsOneWidget);
    expect(find.text('Made for you'), findsOneWidget);

    final Finder card = find.byType(YtmShelfCard).first;
    final ThemeData theme = Theme.of(tester.element(card));
    final Card materialCard = tester.widget(
      find.descendant(of: card, matching: find.byType(Card)).first,
    );
    expect(materialCard.color, theme.colorScheme.surfaceContainerLow);
    expect(
      find.descendant(of: card, matching: find.byType(InkWell)),
      findsOneWidget,
    );
    final Text title = tester.widget(
      find.descendant(of: card, matching: find.text('First Song')),
    );
    expect(title.style?.fontWeight, FontWeight.w600);

    expect(
      find.descendant(
        of: find.byType(YtmPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) =>
              w is AnimatedSwitcher && w.duration == Durations.medium1,
        ),
      ),
      findsOneWidget,
    );
    expect(_bodyKey(tester), const ValueKey<YtmSection>(YtmSection.home));
  });

  testWidgets('section switches and search swap the keyed body with motion', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpDesktopYtm(tester);

    await tester.tap(_sectionSegment('Explore'));
    await tester.pumpAndSettle();
    expect(_bodyKey(tester), const ValueKey<YtmSection>(YtmSection.explore));
    expect(find.text('Explore shelf'), findsOneWidget);

    await tester.enterText(_searchBar(), 'daft punk');
    await tester.pumpAndSettle();
    expect(_bodyKey(tester), const ValueKey<String>('search'));
    expect(find.text('First Song'), findsOneWidget);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'ytmSearch'),
      isNotEmpty,
    );
    expect(
      find.descendant(
        of: find.byType(YtmPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) =>
              w is AnimatedSwitcher && w.duration == Durations.medium1,
        ),
      ),
      findsOneWidget,
    );
  });

  testWidgets('disableAnimations snaps YTM view changes', (
    WidgetTester tester,
  ) async {
    tester.binding.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(
      tester.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );
    await _pumpDesktopYtm(tester);

    expect(
      find.descendant(
        of: find.byType(YtmPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) =>
              w is AnimatedSwitcher && w.duration == Durations.medium1,
        ),
      ),
      findsNothing,
      reason: 'disableAnimations bypasses the transition entirely',
    );
    await tester.tap(_sectionSegment('Explore'));
    await tester.pumpAndSettle();
    expect(_bodyKey(tester), const ValueKey<YtmSection>(YtmSection.explore));
    expect(find.text('Explore shelf'), findsOneWidget);
  });

  testWidgets('compact YTM keeps the 16 dp header gutter', (
    WidgetTester tester,
  ) async {
    await pumpYtm(
      tester,
      size: const Size(360, 800),
      signedIn: true,
      configure: (FakeBridge bridge) => bridge.ytmFeedResult = ytmHomeFeed,
    );
    final Offset pageOrigin = tester.getTopLeft(find.byType(YtmPage));
    final Offset searchTopLeft = tester.getTopLeft(_searchBar());
    expect((searchTopLeft - pageOrigin).dx, closeTo(16, 0.5));
  });
}
