/// YouTube Music sign-in dialog (WP10.2c): Linux browser detection/import,
/// cookies.txt and pasted Cookie header fallbacks, and the Android embedded
/// WebView path. Raw cookie values never appear in the UI after submission.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import 'ytm_test_support.dart';

Future<void> _openSignIn(WidgetTester tester) async {
  await tester.tap(find.text('Sign in').first);
  await tester.pumpAndSettle();
  expect(find.byType(YtmSignInDialog), findsOneWidget);
}

void main() {
  testWidgets('Linux lists detected browsers and imports the chosen one', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmBrowsers = const <YtmBrowserSource>[
          YtmBrowserSource(id: 'brave', label: 'Brave', install: 'native'),
          YtmBrowserSource(id: 'firefox', label: 'Firefox', install: 'flatpak'),
        ];
      },
    );
    await _openSignIn(tester);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmDetectBrowsers'),
      hasLength(1),
    );
    expect(find.text('Brave'), findsOneWidget);
    expect(find.text('Firefox'), findsOneWidget);
    expect(find.text('Import from browser'), findsNWidgets(2));

    await tester.tap(find.text('Import from browser').first);
    await tester.pumpAndSettle();
    final BridgeCall call = bridge.calls.singleWhere(
      (BridgeCall c) => c.name == 'ytmImportCookiesBrowser',
    );
    final List<YtmBrowserSource> sources =
        call.argument! as List<YtmBrowserSource>;
    expect(sources, hasLength(1));
    expect(sources.single.id, 'brave');
  });

  testWidgets(
    'cookies.txt path and pasted header import without showing the secret',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpYtm(
        tester,
        configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
      );
      await _openSignIn(tester);

      await tester.tap(find.text('Import cookies.txt'));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.descendant(
          of: find.byType(AlertDialog),
          matching: find.byType(TextField),
        ),
        '/tmp/cookies.txt',
      );
      await tester.pump();
      await tester.tap(find.widgetWithText(FilledButton, 'Import'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls
            .singleWhere((BridgeCall c) => c.name == 'ytmImportCookiesFile')
            .argument,
        '/tmp/cookies.txt',
      );

      const String cookie =
          'SAPISID=TOPSECRET123; __Secure-3PAPISID=TOPSECRET456';
      await tester.tap(find.text('Paste Cookie header'));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.descendant(
          of: find.byType(AlertDialog),
          matching: find.byType(TextField),
        ),
        cookie,
      );
      await tester.pump();
      await tester.tap(find.widgetWithText(FilledButton, 'Import'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls
            .singleWhere((BridgeCall c) => c.name == 'ytmImportCookiesHeader')
            .argument,
        cookie,
      );
      expect(find.textContaining('TOPSECRET'), findsNothing);
    },
  );

  testWidgets(
    'Android uses the embedded WebView and forwards its cookie header',
    (WidgetTester tester) async {
      const String cookie =
          'SAPISID=ANDROIDSECRET; __Secure-3PAPISID=ANDROIDSECRET2';
      final List<MethodCall> platformCalls = <MethodCall>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        AndroidPlatform.channel,
        (MethodCall call) async {
          platformCalls.add(call);
          if (call.method == 'signInYtm') {
            return cookie;
          }
          return null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          AndroidPlatform.channel,
          null,
        ),
      );

      final FakeBridge bridge = await pumpYtm(
        tester,
        capabilities: const PlatformCapabilities(HostOs.android),
        configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
      );
      await _openSignIn(tester);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmDetectBrowsers'),
        isEmpty,
      );
      expect(find.text('Sign in with YouTube Music'), findsOneWidget);
      expect(find.text('Import cookies.txt'), findsOneWidget);
      expect(find.text('Paste Cookie header'), findsOneWidget);

      await tester.tap(find.text('Sign in with YouTube Music'));
      await tester.pumpAndSettle();
      expect(
        platformCalls.map((MethodCall c) => c.method),
        contains('signInYtm'),
      );
      expect(
        bridge.calls
            .singleWhere((BridgeCall c) => c.name == 'ytmImportCookiesHeader')
            .argument,
        cookie,
      );
      expect(find.textContaining('ANDROIDSECRET'), findsNothing);
    },
  );

  testWidgets('Android WebView cancel keeps the dialog open with no import', (
    WidgetTester tester,
  ) async {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      AndroidPlatform.channel,
      (MethodCall call) async => null,
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        AndroidPlatform.channel,
        null,
      ),
    );
    final FakeBridge bridge = await pumpYtm(
      tester,
      capabilities: const PlatformCapabilities(HostOs.android),
      configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
    );
    await _openSignIn(tester);
    await tester.tap(find.text('Sign in with YouTube Music'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmImportCookiesHeader'),
      isEmpty,
    );
    expect(find.byType(YtmSignInDialog), findsOneWidget);
  });

  testWidgets('a bridge failure shows a structured error, not the raw value', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
    );
    await _openSignIn(tester);
    bridge.ytmError = const rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.ytmOffline,
      message: 'offline',
    );
    await tester.tap(find.text('Paste Cookie header'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.descendant(
        of: find.byType(AlertDialog),
        matching: find.byType(TextField),
      ),
      'SAPISID=SECRETFAIL',
    );
    await tester.pump();
    await tester.tap(find.widgetWithText(FilledButton, 'Import'));
    await tester.pumpAndSettle();
    expect(find.text("Can't reach YouTube Music"), findsOneWidget);
    expect(find.textContaining('SECRETFAIL'), findsNothing);
  });

  testWidgets(
    'Windows uses embedded WebView2 sign-in and forwards its cookie header',
    (WidgetTester tester) async {
      const String cookie =
          'SAPISID=WINSECRET; __Secure-3PAPISID=WINSECRET2';
      final List<MethodCall> platformCalls = <MethodCall>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        AndroidPlatform.channel,
        (MethodCall call) async {
          platformCalls.add(call);
          if (call.method == 'signInYtm') {
            return cookie;
          }
          return null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          AndroidPlatform.channel,
          null,
        ),
      );

      final FakeBridge bridge = await pumpYtm(
        tester,
        capabilities: const PlatformCapabilities(HostOs.windows),
        configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
      );
      await _openSignIn(tester);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmDetectBrowsers'),
        isEmpty,
      );
      expect(find.text('Sign in with YouTube Music'), findsOneWidget);
      expect(find.text('Import cookies.txt'), findsOneWidget);
      expect(find.text('Paste Cookie header'), findsOneWidget);

      await tester.tap(find.text('Sign in with YouTube Music'));
      await tester.pumpAndSettle();
      expect(
        platformCalls.map((MethodCall c) => c.method),
        contains('signInYtm'),
      );
      expect(
        bridge.calls
            .singleWhere((BridgeCall c) => c.name == 'ytmImportCookiesHeader')
            .argument,
        cookie,
      );
      expect(find.textContaining('WINSECRET'), findsNothing);
    },
  );

  testWidgets(
    'Windows WebView2 unavailable shows an error while keeping cookie fallbacks',
    (WidgetTester tester) async {
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        AndroidPlatform.channel,
        (MethodCall call) async {
          if (call.method == 'signInYtm') {
            throw PlatformException(
              code: 'webview2_unavailable',
              message: 'Microsoft Edge WebView2 Runtime is not installed.',
            );
          }
          return null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          AndroidPlatform.channel,
          null,
        ),
      );

      final FakeBridge bridge = await pumpYtm(
        tester,
        capabilities: const PlatformCapabilities(HostOs.windows),
        configure: (FakeBridge b) => b.ytmFeedResult = ytmHomeFeed,
      );
      await _openSignIn(tester);
      await tester.tap(find.text('Sign in with YouTube Music'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmImportCookiesHeader'),
        isEmpty,
      );
      expect(find.byType(YtmSignInDialog), findsOneWidget);
      expect(find.text('Not available on this device'), findsOneWidget);
      expect(
        find.text("This action isn't supported in YouTube Music here."),
        findsOneWidget,
      );
      expect(find.text('Import cookies.txt'), findsOneWidget);
      expect(find.text('Paste Cookie header'), findsOneWidget);
    },
  );
}
