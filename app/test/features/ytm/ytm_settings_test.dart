/// Settings → Online sources YouTube Music controls (WP10.2c, D-31):
/// compiled-only visibility, account status/sign-in, all saved fields and
/// Settings search in English and Vietnamese.
library;

import 'dart:convert';

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/app_language.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_search_field.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

Finder _switchFor(String label) => find.descendant(
  of: find.ancestor(
    of: find.text(label),
    matching: find.byType(SwitchListTile),
  ),
  matching: find.byType(Switch),
);

Finder _settingsSearchField() => find.descendant(
  of: find.byType(SettingsSearchField),
  matching: find.byType(TextField),
);

Future<void> _openOnline(WidgetTester tester) async {
  containerOf(tester).read(routerProvider).go('/settings/online');
  await tester.pumpAndSettle();
}

Future<void> _tapVisible(WidgetTester tester, Finder finder) async {
  await tester.ensureVisible(finder);
  await tester.pumpAndSettle();
  await tester.tap(finder);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('YTM controls are hidden when the build has no YTM support', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1920, 1080));
    await _openOnline(tester);
    expect(find.text('YouTube Music'), findsNothing);
    expect(find.text('Enable YouTube Music'), findsNothing);
    await tester.enterText(_settingsSearchField(), 'youtube');
    await tester.pumpAndSettle();
    expect(find.text('No settings match “youtube”'), findsOneWidget);
  });

  testWidgets('every YTM control renders when compiled and saves each field', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults(),
    );
    await _openOnline(tester);

    for (final String text in <String>[
      'YouTube Music',
      'Enable YouTube Music',
      'Account',
      'Signed out',
      'Audio quality',
      'Auto-play radio at end of queue',
      'Music video max height',
      'Auto-play music video',
      'Show YouTube Music button on Discord',
    ]) {
      expect(find.text(text), findsWidgets, reason: text);
    }

    await _tapVisible(tester, _switchFor('Enable YouTube Music'));
    expect(bridge.appSettings.ytmEnabled, isTrue);

    await _tapVisible(tester, _switchFor('Auto-play radio at end of queue'));
    expect(bridge.appSettings.ytmAutoplayRadio, isFalse);

    await _tapVisible(tester, _switchFor('Auto-play music video'));
    expect(bridge.appSettings.ytmVideoAutoplay, isTrue);

    await _tapVisible(
      tester,
      _switchFor('Show YouTube Music button on Discord'),
    );
    expect(bridge.appSettings.ytmDiscordButton, isFalse);

    await _tapVisible(tester, find.text('Normal'));
    expect(bridge.appSettings.ytmQuality, YtmQuality.normal);

    await _tapVisible(tester, find.text('720p'));
    expect(bridge.appSettings.ytmVideoMaxHeight, YtmVideoMaxHeight.p720);

    // A second look confirms the values survived in the persisted struct.
    expect(bridge.appSettings.ytmEnabled, isTrue);
    expect(bridge.appSettings.ytmVideoAutoplay, isTrue);
    expect(bridge.appSettings.ytmDiscordButton, isFalse);
  });

  testWidgets('signed-in account shows status and signs out', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(
        ytmCompiled: true,
        ytmAuth: const YtmAuthState(
          signedIn: true,
          accountName: 'Listener',
          authEpoch: 2,
        ),
      ),
      settings: AppSettings.defaults().copyWith(ytmEnabled: true),
    );
    await _openOnline(tester);
    expect(find.text('Signed in as Listener'), findsOneWidget);
    await _tapVisible(tester, find.text('Sign out'));
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmSignOut'),
      hasLength(1),
    );
  });

  testWidgets('signed-out account opens the sign-in dialog', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults().copyWith(ytmEnabled: true),
    );
    await _openOnline(tester);
    expect(find.text('Signed out'), findsOneWidget);
    await _tapVisible(tester, find.text('Sign in'));
    expect(find.byType(YtmSignInDialog), findsOneWidget);
    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();
    expect(find.byType(YtmSignInDialog), findsNothing);
  });

  testWidgets('expired account shows reauth status and dismisses notice', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(
        ytmCompiled: true,
        ytmAuth: const YtmAuthState(
          signedIn: false,
          needsReauth: 'expired',
          authEpoch: 3,
        ),
      ),
      settings: AppSettings.defaults().copyWith(ytmEnabled: true),
    );
    await _openOnline(tester);
    expect(find.text('Session expired'), findsOneWidget);
    expect(find.text('Sign in again'), findsOneWidget);
    await _tapVisible(tester, find.text('Dismiss'));
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmDismissReauthNotice'),
      hasLength(1),
    );
  });

  testWidgets('Settings search finds every YTM row (English)', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults(),
    );
    await _openOnline(tester);
    for (final String title in <String>[
      'Enable YouTube Music',
      'Account',
      'Audio quality',
      'Auto-play radio at end of queue',
      'Music video max height',
      'Auto-play music video',
      'Show YouTube Music button on Discord',
    ]) {
      await tester.enterText(_settingsSearchField(), title);
      await tester.pumpAndSettle();
      expect(find.text(title), findsWidgets, reason: title);
    }
  });

  testWidgets('Vietnamese YTM settings render and are searchable', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults(),
      uiState: <String, String>{languageUiKey: jsonEncode('vi')},
    );
    await _openOnline(tester);
    expect(find.text('Bật YouTube Music'), findsOneWidget);
    expect(find.text('Chất lượng âm thanh'), findsOneWidget);
    expect(find.text('Tự động phát radio khi hết hàng đợi'), findsOneWidget);
    expect(find.text('Chiều cao tối đa của video nhạc'), findsOneWidget);
    expect(find.text('Tự động phát video nhạc'), findsOneWidget);
    expect(find.text('Hiện nút YouTube Music trên Discord'), findsOneWidget);

    await tester.enterText(_settingsSearchField(), 'youtube');
    await tester.pumpAndSettle();
    expect(find.text('Bật YouTube Music'), findsWidgets);
    await tester.enterText(_settingsSearchField(), 'chất lượng âm thanh');
    await tester.pumpAndSettle();
    expect(find.text('Chất lượng âm thanh'), findsWidgets);
  });
}
