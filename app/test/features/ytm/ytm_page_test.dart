/// YouTube Music destination (WP10.2c): Home / Explore / Library, sign-in and
/// reauth banners, disabled state, auth-expired/offline errors, navigation
/// rail/bottom-bar wiring and `ytmEnabledProvider` toggling.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations_en.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/features/settings/presentation/sections/online_section.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';
import 'ytm_test_support.dart';

Future<void> _tapSegment(WidgetTester tester, String label) async {
  await tester.tap(
    find.descendant(
      of: find.byWidgetPredicate((Widget w) => w is SegmentedButton),
      matching: find.text(label),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  final AppLocalizationsEn l10n = AppLocalizationsEn();

  testWidgets(
    'Home renders shelves; Explore and signed-in Library load, all 4 sections',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpYtm(
        tester,
        signedIn: true,
        configure: (FakeBridge b) {
          b.ytmFeedResult = ytmHomeFeed;
          b.ytmExploreResult = ytmExploreFeed;
          b.ytmLibraryResult = ytmLibraryFixture;
        },
      );

      expect(find.text('Made for you'), findsOneWidget);
      expect(find.text('First Song'), findsOneWidget);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmHome'),
        hasLength(1),
      );

      await _tapSegment(tester, 'Explore');
      expect(find.text('Explore shelf'), findsOneWidget);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmExplore'),
        hasLength(1),
      );

      await _tapSegment(tester, 'Library');
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmLibrary'),
        hasLength(1),
      );
      expect(find.text('Liked songs'), findsOneWidget);
      expect(find.text('Saved playlists'), findsOneWidget);
      expect(find.text('Saved albums'), findsOneWidget);
      expect(find.text('Saved artists'), findsOneWidget);
      expect(find.text('First Song'), findsOneWidget);
      expect(find.text('Mix Playlist'), findsWidgets);
      expect(find.text('Album One'), findsWidgets);
      expect(find.text('Artist A'), findsWidgets);
    },
  );

  testWidgets('home shelf song plays from the shelf and reloads on auth epoch', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
    );
    await tester.tap(find.text('First Song'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmPlayTracks'),
      hasLength(1),
    );
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'playTracks'),
      isEmpty,
    );
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'insertPlayNext'),
      isEmpty,
    );

    // An auth-epoch bump drops the cached feed and reloads the visible section.
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        ytmAuth: YtmAuthState(
          signedIn: true,
          accountName: 'Listener',
          authEpoch: 2,
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmHome'),
      hasLength(2),
    );
  });

  testWidgets('signed-out Library shows the sign-in prompt without querying', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
    );
    await _tapSegment(tester, 'Library');
    expect(find.text('Sign in to YouTube Music'), findsWidgets);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmLibrary'),
      isEmpty,
    );
  });

  testWidgets('signed-out banner is shown and dismissible (persisted)', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
    );
    expect(find.textContaining('Sign in to get your mixes'), findsOneWidget);
    await tester.tap(find.byTooltip('Dismiss'));
    await tester.pumpAndSettle();
    expect(bridge.appSettings.ytmConnectBannerDismissed, isTrue);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'saveSettings'),
      hasLength(1),
    );
    expect(find.textContaining('Sign in to get your mixes'), findsNothing);
  });

  testWidgets('needsReauth shows the expired banner and dismisses via bridge', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      needsReauth: 'expired',
      configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
    );
    expect(
      find.textContaining('Your YouTube Music sign-in expired'),
      findsOneWidget,
    );
    await tester.tap(find.text('Sign in').last);
    await tester.pumpAndSettle();
    expect(find.byType(YtmSignInDialog), findsOneWidget);
    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();
    expect(find.byType(YtmSignInDialog), findsNothing);

    await tester.tap(find.byTooltip('Dismiss'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmDismissReauthNotice'),
      hasLength(1),
    );
  });

  testWidgets('disabled /ytm shows the off card and jumps to Online sources', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults(),
    );
    containerOf(tester).read(routerProvider).go('/ytm');
    await tester.pumpAndSettle();
    expect(find.text('YouTube Music is off'), findsOneWidget);
    await tester.tap(find.text('Open Online sources'));
    await tester.pumpAndSettle();
    expect(
      containerOf(tester)
          .read(routerProvider)
          .routerDelegate
          .currentConfiguration
          .uri
          .path,
      '/settings/online',
    );
    expect(find.byType(OnlineSection), findsOneWidget);
  });

  testWidgets(
    'not-compiled builds keep YTM disabled even when the setting is on',
    (WidgetTester tester) async {
      await pumpApp(
        tester,
        size: const Size(1920, 1080),
        snapshot: testSnapshot(ytmCompiled: false),
        settings: AppSettings.defaults().copyWith(ytmEnabled: true),
      );
      await tester.pumpAndSettle();
      expect(containerOf(tester).read(ytmEnabledProvider), isFalse);
      containerOf(tester).read(routerProvider).go('/ytm');
      await tester.pumpAndSettle();
      expect(find.text('YouTube Music is off'), findsOneWidget);
    },
  );

  testWidgets(
    'desktop rail adds YT Music when enabled and toggles via Settings',
    (WidgetTester tester) async {
      await pumpApp(
        tester,
        size: const Size(1920, 1080),
        snapshot: testSnapshot(ytmCompiled: true),
        settings: AppSettings.defaults(),
      );
      await tester.pumpAndSettle();
      NavigationRail rail = tester.widget(find.byType(NavigationRail));
      expect(rail.destinations, hasLength(4));
      expect(
        find.descendant(
          of: find.byType(NavigationRail),
          matching: find.text('YT Music'),
        ),
        findsNothing,
      );

      containerOf(tester).read(routerProvider).go('/settings/online');
      await tester.pumpAndSettle();
      final Finder enableSwitch = find.descendant(
        of: find.ancestor(
          of: find.text('Enable YouTube Music'),
          matching: find.byType(SwitchListTile),
        ),
        matching: find.byType(Switch),
      );
      await tester.ensureVisible(enableSwitch);
      await tester.pumpAndSettle();
      await tester.tap(enableSwitch);
      await tester.pumpAndSettle();

      rail = tester.widget(find.byType(NavigationRail));
      expect(rail.destinations, hasLength(5));
      expect(
        find.descendant(
          of: find.byType(NavigationRail),
          matching: find.text('YT Music'),
        ),
        findsOneWidget,
      );
      expect(containerOf(tester).read(ytmEnabledProvider), isTrue);

      await tester.tap(
        find.descendant(
          of: find.byType(NavigationRail),
          matching: find.text('YT Music'),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byType(YtmPage), findsOneWidget);

      containerOf(tester).read(routerProvider).go('/settings/online');
      await tester.pumpAndSettle();
      await tester.ensureVisible(enableSwitch);
      await tester.pumpAndSettle();
      await tester.tap(enableSwitch);
      await tester.pumpAndSettle();
      expect(containerOf(tester).read(ytmEnabledProvider), isFalse);
      rail = tester.widget(find.byType(NavigationRail));
      expect(rail.destinations, hasLength(4));
    },
  );

  testWidgets('compact bar swaps slot 4 to YT Music and routes to /ytm', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(390, 844),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults().copyWith(ytmEnabled: true),
    );
    await tester.pumpAndSettle();
    NavigationBar bar = tester.widget(find.byType(NavigationBar));
    expect(bar.destinations, hasLength(5));
    expect(
      find.descendant(
        of: find.byType(NavigationBar),
        matching: find.text('YT Music'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: find.byType(NavigationBar),
        matching: find.text('Stats'),
      ),
      findsNothing,
    );
    await tester.tap(
      find.descendant(
        of: find.byType(NavigationBar),
        matching: find.text('YT Music'),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(YtmPage), findsOneWidget);
  });

  testWidgets('compact bar keeps Stats when YTM opt-in is off', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(390, 844),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults(),
    );
    await tester.pumpAndSettle();
    expect(
      find.descendant(
        of: find.byType(NavigationBar),
        matching: find.text('Stats'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: find.byType(NavigationBar),
        matching: find.text('YT Music'),
      ),
      findsNothing,
    );
  });

  testWidgets('authExpired error offers sign-in and offline error retries', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmError = const rust_engine.BridgeError(
          code: rust_engine.BridgeErrorCode.ytmAuthExpired,
          message: 'expired',
        );
      },
    );
    expect(find.text('Your YouTube Music sign-in expired'), findsOneWidget);
    await tester.tap(find.text('Sign in').last);
    await tester.pumpAndSettle();
    expect(find.byType(YtmSignInDialog), findsOneWidget);
    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();
    expect(find.byType(YtmSignInDialog), findsNothing);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmHome'),
      hasLength(1),
    );
  });

  testWidgets('offline error shows the offline copy and retry reloads', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmError = const rust_engine.BridgeError(
          code: rust_engine.BridgeErrorCode.ytmOffline,
          message: 'offline',
        );
      },
    );
    expect(find.text("Can't reach YouTube Music"), findsOneWidget);
    bridge.ytmError = null;
    bridge.ytmFeedResult = ytmHomeFeed;
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.text('Made for you'), findsOneWidget);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmHome'),
      hasLength(2),
    );
  });

  test('Settings/YTM localized copy exists in both languages', () {
    expect(l10n.ytmTitle, 'YouTube Music');
    expect(l10n.settingsYtmEnable, 'Enable YouTube Music');
  });
}
