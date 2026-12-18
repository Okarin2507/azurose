/// Close-to-tray and window requests (WP5.8): the close decision, the first-close
/// "Background play" prompt (O11), hide-instead-of-quit, and Raise/Toggle/ToggleMiniPlayer
/// reaching the runner window channel.
library;

import 'dart:ui' show AppExitResponse;

import 'package:azurose/app/app_theme.dart';
import 'package:azurose/app/close_to_tray.dart';
import 'package:azurose/app/shell/app_shell.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/app/shell/desktop_mini_player_surface.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter/widgets.dart'
    show
        Builder,
        BuildContext,
        MediaQuery,
        MediaQueryData,
        ModalRoute,
        SizedBox,
        ValueKey,
        Widget;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart'
    show AlwaysStoppedAnimation, MaterialApp, MaterialPageRoute;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const MethodChannel _windowChannel = MethodChannel('azurose/window');

/// Records every `azurose/window` call the app makes (raise/hide/minimize/...).
List<String> _mockWindowChannel(WidgetTester tester) {
  final List<String> calls = <String>[];
  tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
    _windowChannel,
    (MethodCall call) async {
      calls.add(call.method);
      return call.method == 'isMaximized' ? false : null;
    },
  );
  addTearDown(
    () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      _windowChannel,
      null,
    ),
  );
  return calls;
}

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

AppSnapshot _traySnapshot() =>
    testSnapshot(platform: const PlatformState(trayAvailable: true));

void main() {
  group('resolveCloseAction', () {
    test('asks only when unset and a tray exists', () {
      expect(
        resolveCloseAction(minimizeToTray: null, trayAvailable: true),
        CloseAction.ask,
      );
      expect(
        resolveCloseAction(minimizeToTray: true, trayAvailable: true),
        CloseAction.hideToTray,
      );
      expect(
        resolveCloseAction(minimizeToTray: false, trayAvailable: true),
        CloseAction.quit,
      );
    });

    test('without a tray every close quits', () {
      for (final bool? choice in <bool?>[null, true, false]) {
        expect(
          resolveCloseAction(minimizeToTray: choice, trayAvailable: false),
          CloseAction.quit,
          reason: 'minimizeToTray=$choice with no tray',
        );
      }
    });
  });

  testWidgets('closing to the tray hides the window and keeps the engine', (
    WidgetTester tester,
  ) async {
    final List<String> windowCalls = _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: true);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();

    expect(await response, AppExitResponse.cancel);
    expect(windowCalls, contains('hideWindow'));
    expect(
      _calls(bridge, 'shutdown'),
      isEmpty,
      reason: 'hide-to-tray must not stop the engine',
    );
  });

  testWidgets('the first close asks, Minimize hides and remembers', (
    WidgetTester tester,
  ) async {
    final List<String> windowCalls = _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: null);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();

    expect(find.text('Background play'), findsOneWidget);

    await tester.tap(find.text('Remember my choice'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Minimize'));
    await tester.pumpAndSettle();

    expect(await response, AppExitResponse.cancel);
    expect(windowCalls, contains('hideWindow'));
    expect(_calls(bridge, 'shutdown'), isEmpty);
    expect(
      bridge.appSettings.minimizeToTray,
      isTrue,
      reason: '"Remember my choice" persists Minimize to tray',
    );
  });

  testWidgets('dismissing the prompt keeps the window open', (
    WidgetTester tester,
  ) async {
    final List<String> windowCalls = _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: null);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();
    expect(find.text('Background play'), findsOneWidget);

    await tester.tapAt(const Offset(8, 8));
    await tester.pumpAndSettle();

    expect(await response, AppExitResponse.cancel);
    expect(windowCalls, isNot(contains('hideWindow')));
    expect(_calls(bridge, 'shutdown'), isEmpty);
    expect(bridge.appSettings.minimizeToTray, isNull);
  });

  testWidgets('Quit in the prompt flushes and exits, remembering if asked', (
    WidgetTester tester,
  ) async {
    _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: null);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remember my choice'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Quit'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'shutdown'), hasLength(1));
    expect(bridge.appSettings.minimizeToTray, isFalse);

    // The remembered choice saved settings first (fake seq 2); the stop lands at seq 3.
    bridge.emit(const ProjectionEvent(seq: 3, engineStopped: true));
    await tester.pumpAndSettle();
    expect(await response, AppExitResponse.exit);
  });

  testWidgets('with the choice set to Quit the window exits without asking', (
    WidgetTester tester,
  ) async {
    final List<String> windowCalls = _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: false);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();
    expect(find.text('Background play'), findsNothing);

    bridge.emit(const ProjectionEvent(seq: 2, engineStopped: true));
    await tester.pumpAndSettle();
    expect(await response, AppExitResponse.exit);
    expect(windowCalls, isNot(contains('hideWindow')));
  });

  testWidgets('Raise/Toggle/ToggleMiniPlayer drive the runner window', (
    WidgetTester tester,
  ) async {
    final List<String> windowCalls = _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    windowCalls.clear();

    bridge.emit(
      const ProjectionEvent(seq: 2, windowAction: WindowAction.raise),
    );
    await tester.pumpAndSettle();
    bridge.emit(
      const ProjectionEvent(seq: 3, windowAction: WindowAction.raise),
    );
    await tester.pumpAndSettle();
    expect(
      windowCalls.where((String method) => method == 'raiseWindow'),
      hasLength(2),
      reason: 'a repeated Raise is a fresh edge, not a sticky state',
    );

    bridge.emit(
      const ProjectionEvent(seq: 4, windowAction: WindowAction.toggle),
    );
    await tester.pumpAndSettle();
    expect(
      windowCalls.last,
      'hideWindow',
      reason: 'Toggle on a shown window hides it to the tray',
    );

    bridge.emit(
      const ProjectionEvent(seq: 5, windowAction: WindowAction.toggle),
    );
    await tester.pumpAndSettle();
    expect(
      windowCalls.last,
      'raiseWindow',
      reason: 'Toggle on a hidden window brings it back',
    );

    bridge.emit(
      const ProjectionEvent(
        seq: 6,
        windowAction: WindowAction.toggleMiniPlayer,
      ),
    );
    await tester.pumpAndSettle();
    expect(
      windowCalls.last,
      'enterMiniMode',
      reason: 'WP5.20b: ToggleMiniPlayer enters the desktop mini-player card',
    );
    expect(
      find.byType(DesktopMiniPlayerSurface),
      findsOneWidget,
      reason: 'the mini-player surface replaces the shell chrome',
    );
  });

  testWidgets('the power-saver tier disables animations', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(
        platform: const PlatformState(
          power: PowerTier(
            profile: PowerProfile.powerSaver,
            tier: RenderTier(
              enableAnimations: false,
              pollIntervalMs: 1000,
              scanThreads: 2,
            ),
          ),
        ),
      ),
    );
    expect(
      MediaQuery.disableAnimationsOf(tester.element(find.byType(AppShell))),
      isTrue,
      reason: 'power saver pauses animations (legacy parity)',
    );
  });

  testWidgets('the Animations setting off disables animations', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(
      enableAnimations: false,
    );
    bridge.emit(const ProjectionEvent(seq: 2, settingsChanged: true));
    await tester.pumpAndSettle();
    expect(
      MediaQuery.disableAnimationsOf(tester.element(find.byType(AppShell))),
      isTrue,
    );
  });

  // ---- Review r1 ----

  testWidgets('the title-bar Close button hides to tray instead of popping', (
    WidgetTester tester,
  ) async {
    // Review r1 blocker: the button used SystemNavigator.pop, which on Linux quits
    // the GTK app directly — no close-to-tray, no flush. It now runs the cancelable
    // request itself; with MinimizeToTray on, that hides the window and stops nothing.
    final List<String> platformCalls = <String>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (MethodCall call) async {
        platformCalls.add(call.method);
        return switch (call.method) {
          'SystemNavigator.pop' => <String, Object?>{'response': 'exit'},
          _ when call.method.contains('LiveText') => false,
          _ when call.method.contains('Clipboard') => <String, Object?>{
            'value': false,
          },
          _ => null,
        };
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        null,
      ),
    );
    final List<String> windowCalls = _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: true);

    expect(find.byTooltip('Close'), findsOneWidget);
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();

    expect(
      windowCalls,
      contains('hideWindow'),
      reason: 'Close took the close-to-tray path, not a direct quit',
    );
    expect(_calls(bridge, 'shutdown'), isEmpty);
    expect(
      platformCalls,
      isNot(contains('SystemNavigator.pop')),
      reason: 'pop on Linux quits GTK directly, bypassing the observer (r1 blocker)',
    );
  });

  testWidgets('a quit under the open prompt dismisses it and exits', (
    WidgetTester tester,
  ) async {
    _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: null);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();
    expect(find.text('Background play'), findsOneWidget);

    // Tray Exit / SIGTERM lands while the prompt is open.
    bridge.emit(const ProjectionEvent(seq: 2, quitRequested: true));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'shutdown'), hasLength(1));

    bridge.emit(const ProjectionEvent(seq: 3, engineStopped: true));
    await tester.pumpAndSettle();

    expect(
      find.text('Background play'),
      findsNothing,
      reason: 'the prompt loses the race and is dismissed, not left hanging',
    );
    expect(await response, AppExitResponse.exit);
  });

  testWidgets('a second close joins the in-flight one, one prompt only', (
    WidgetTester tester,
  ) async {
    final List<String> windowCalls = _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: _traySnapshot(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: null);

    final Future<AppExitResponse> first = tester.binding.handleRequestAppExit();
    await tester.pumpAndSettle();
    final Future<AppExitResponse> second = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();

    expect(
      find.text('Background play'),
      findsOneWidget,
      reason: 'no stacked second prompt',
    );

    await tester.tap(find.text('Minimize'));
    await tester.pumpAndSettle();

    expect(await first, AppExitResponse.cancel);
    expect(await second, AppExitResponse.cancel);
    expect(
      windowCalls.where((String method) => method == 'hideWindow'),
      hasLength(1),
    );
  });

  testWidgets(
    'Remember re-reads settings instead of reverting meanwhile changes',
    (WidgetTester tester) async {
      _mockWindowChannel(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1920, 1080),
        snapshot: _traySnapshot(),
      );
      bridge.appSettings = AppSettings.defaults().copyWith(
        minimizeToTray: null,
        watchFolders: false,
      );

      final Future<AppExitResponse> response = tester.binding
          .handleRequestAppExit();
      await tester.pumpAndSettle();
      expect(find.text('Background play'), findsOneWidget);

      // While the prompt is open the tray toggles Watch folders (engine-side change).
      bridge.appSettings = bridge.appSettings.copyWith(watchFolders: true);

      await tester.tap(find.text('Remember my choice'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Minimize'));
      await tester.pumpAndSettle();

      expect(await response, AppExitResponse.cancel);
      expect(bridge.appSettings.minimizeToTray, isTrue);
      expect(
        bridge.appSettings.watchFolders,
        isTrue,
        reason: 'the save must not revert the tray toggle made meanwhile',
      );
    },
  );

  testWidgets('page transitions are skipped when animations are disabled', (
    WidgetTester tester,
  ) async {
    const AnimationsAwarePageTransitionsBuilder builder =
        AnimationsAwarePageTransitionsBuilder();
    const SizedBox child = SizedBox(key: ValueKey<String>('page'));
    Widget? built;

    Future<void> pumpWithFlag(bool disabled) async {
      await tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: MediaQueryData(disableAnimations: disabled),
            child: Builder(
              builder: (BuildContext context) {
                built = builder.buildTransitions<void>(
                  MaterialPageRoute<void>(
                    builder: (BuildContext context) => child,
                  ),
                  context,
                  const AlwaysStoppedAnimation<double>(0.5),
                  const AlwaysStoppedAnimation<double>(0),
                  child,
                );
                return const SizedBox();
              },
            ),
          ),
        ),
      );
      await tester.pump();
    }

    await pumpWithFlag(true);
    expect(
      identical(built, child),
      isTrue,
      reason: 'disabled animations return the page unanimated',
    );

    await pumpWithFlag(false);
    expect(
      identical(built, child),
      isFalse,
      reason: 'enabled animations delegate to the stock transition',
    );
  });

  testWidgets('the close prompt has no entrance animation when disabled', (
    WidgetTester tester,
  ) async {
    _mockWindowChannel(tester);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(
        platform: const PlatformState(
          trayAvailable: true,
          power: PowerTier(
            profile: PowerProfile.powerSaver,
            tier: RenderTier(
              enableAnimations: false,
              pollIntervalMs: 1000,
              scanThreads: 2,
            ),
          ),
        ),
      ),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(minimizeToTray: null);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();
    expect(find.text('Background play'), findsOneWidget);

    final ModalRoute<dynamic>? route = ModalRoute.of(
      tester.element(find.text('Background play')),
    );
    expect(
      route?.transitionDuration,
      Duration.zero,
      reason: 'power saver zeroes the dialog entrance, not just the flag',
    );

    await tester.tap(find.text('Minimize'));
    await tester.pumpAndSettle();
    expect(await response, AppExitResponse.cancel);
  });

  testWidgets('minimise marks the window not-visible so Toggle restores it', (
    WidgetTester tester,
  ) async {
    final List<String> calls = _mockWindowChannel(tester);
    final WindowControls controls = WindowControls();
    addTearDown(controls.dispose);

    expect(controls.visible.value, isTrue);
    await controls.minimize();
    expect(controls.visible.value, isFalse);

    await controls.toggleVisible();
    expect(calls, containsAllInOrder(<String>['minimize', 'raiseWindow']));
    expect(controls.visible.value, isTrue);
  });
}
