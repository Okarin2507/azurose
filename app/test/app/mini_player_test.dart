/// Desktop mini-player window (S12, UX_SPEC §2.4 item 6, D-30 / WP5.20b):
/// window channel controls, the mode controller and its `ui.mini_x`/`ui.mini_y`
/// persistence, Ctrl+M / Esc / overflow wiring, the mini surface contents, and
/// overflow-free layouts at 340x128 and 380x148.
library;

import 'dart:async';

import 'package:azurose/app/shell/desktop_mini_player_surface.dart';
import 'package:azurose/app/shell/desktop_top_nav.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const MethodChannel _windowChannel = MethodChannel('azurose/window');

const QueueState _queue = QueueState(
  revision: 1,
  playNextLen: 0,
  sourceLen: 3,
  playNextPos: 0,
  shuffle: false,
  repeat: RepeatMode.off,
  canNext: true,
  canPrevious: true,
);

AppSnapshot _playing() => testSnapshot(
  current: testTrack,
  playing: true,
  positionS: 40,
  durationS: 240,
  queue: _queue,
);

List<MethodCall> _mockWindowChannel(
  WidgetTester tester, {
  int exitX = 120,
  int exitY = 80,
}) {
  final List<MethodCall> calls = <MethodCall>[];
  tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
    _windowChannel,
    (MethodCall call) async {
      calls.add(call);
      return switch (call.method) {
        'isMaximized' => false,
        'enterMiniMode' => true,
        'exitMiniMode' => <String, int>{'x': exitX, 'y': exitY},
        _ => null,
      };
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

Future<void> _pressCtrlM(WidgetTester tester) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  await tester.sendKeyEvent(LogicalKeyboardKey.keyM);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  await tester.pumpAndSettle();
}

Future<void> _enterMini(WidgetTester tester) async {
  await containerOf(tester).read(miniPlayerModeProvider.notifier).enter();
  await tester.pumpAndSettle();
}

Future<void> _resizeTo(WidgetTester tester, Size size) async {
  tester.view.physicalSize = size;
  await tester.pumpAndSettle();
}

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

void main() {
  group('WindowControls mini mode', () {
    testWidgets('enterMiniMode sends geometry and exitMiniMode parses (x, y)', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(
        tester,
        exitX: 12,
        exitY: 34,
      );
      final WindowControls controls = WindowControls();
      addTearDown(controls.dispose);

      final bool entered = await controls.enterMiniMode(
        x: 10,
        y: 20,
        width: 400,
        height: 150,
      );
      expect(entered, isTrue);
      expect(calls.single.method, 'enterMiniMode');
      expect(calls.single.arguments, <String, Object?>{
        'x': 10,
        'y': 20,
        'width': 400,
        'height': 150,
      });

      final ({int x, int y})? position = await controls.exitMiniMode();
      expect(position, (x: 12, y: 34));
      expect(calls.last.method, 'exitMiniMode');
    });

    testWidgets('both calls soft-fail without a runner channel', (
      WidgetTester tester,
    ) async {
      // A missing platform implementation answers with a null reply, which
      // MethodChannel turns into MissingPluginException.
      tester.binding.defaultBinaryMessenger.setMockMessageHandler(
        _windowChannel.name,
        (ByteData? message) async => null,
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMessageHandler(
          _windowChannel.name,
          null,
        ),
      );
      final WindowControls controls = WindowControls();
      addTearDown(controls.dispose);

      expect(await controls.enterMiniMode(), isFalse);
      expect(await controls.exitMiniMode(), isNull);
    });
  });

  group('MiniPlayerModeController', () {
    testWidgets('enters at the saved ui.mini_x/y and persists on exit', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
        uiState: <String, String>{miniXUiKey: '140', miniYUiKey: '90'},
      );
      calls.clear();
      final container = containerOf(tester);

      await container.read(miniPlayerModeProvider.notifier).enter();
      await tester.pumpAndSettle();
      expect(container.read(miniPlayerModeProvider), isTrue);
      final MethodCall enter = calls.firstWhere(
        (MethodCall call) => call.method == 'enterMiniMode',
      );
      expect(enter.arguments, <String, Object?>{
        'x': 140,
        'y': 90,
        'width': 380,
        'height': 148,
      });

      await container.read(miniPlayerModeProvider.notifier).exit();
      await tester.pumpAndSettle();
      expect(container.read(miniPlayerModeProvider), isFalse);
      expect(calls.last.method, 'exitMiniMode');
      expect(bridge.uiStateStore[miniXUiKey], '120');
      expect(bridge.uiStateStore[miniYUiKey], '80');
    });

    testWidgets('a saved position without both coordinates is ignored', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
        uiState: <String, String>{miniXUiKey: '140'},
      );
      calls.clear();
      await _enterMini(tester);
      final MethodCall enter = calls.firstWhere(
        (MethodCall call) => call.method == 'enterMiniMode',
      );
      final Map<Object?, Object?> args =
          enter.arguments as Map<Object?, Object?>;
      expect(args.containsKey('x'), isFalse);
      expect(args.containsKey('y'), isFalse);
    });

    testWidgets('position persistence is best-effort and non-blocking', (
      WidgetTester tester,
    ) async {
      _mockWindowChannel(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
      );
      final container = containerOf(tester);
      await _enterMini(tester);

      final Completer<void> gate = Completer<void>();
      bridge.setUiStateGates.add(gate);
      await container.read(miniPlayerModeProvider.notifier).exit();
      await tester.pump();
      expect(
        container.read(miniPlayerModeProvider),
        isFalse,
        reason: 'state leaves mini mode before storage answers',
      );
      expect(bridge.uiStateStore.containsKey(miniXUiKey), isFalse);

      gate.complete();
      await tester.pumpAndSettle();
      expect(bridge.uiStateStore[miniXUiKey], '120');
      expect(bridge.uiStateStore[miniYUiKey], '80');
    });

    testWidgets('a concurrent toggle is ignored while enter is in flight', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
      );
      calls.clear();
      final Completer<Map<String, String>> gate =
          Completer<Map<String, String>>();
      bridge.uiStateGate = gate;
      final container = containerOf(tester);
      final MiniPlayerModeController controller = container.read(
        miniPlayerModeProvider.notifier,
      );

      final Future<void> first = controller.toggle();
      final Future<void> second = controller.toggle();
      gate.complete(<String, String>{});
      await Future.wait<void>(<Future<void>>[first, second]);
      await tester.pumpAndSettle();

      expect(container.read(miniPlayerModeProvider), isTrue);
      expect(
        calls.where((MethodCall call) => call.method == 'enterMiniMode'),
        hasLength(1),
      );
    });

    testWidgets('Ctrl+M is inert off desktop', (WidgetTester tester) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
        capabilities: const PlatformCapabilities(HostOs.android),
      );
      calls.clear();
      await _pressCtrlM(tester);

      expect(containerOf(tester).read(miniPlayerModeProvider), isFalse);
      expect(
        calls.where((MethodCall call) => call.method == 'enterMiniMode'),
        isEmpty,
      );
    });
  });

  group('mini-player wiring', () {
    testWidgets('Ctrl+M enters the surface and Ctrl+M exits it', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
        uiState: <String, String>{miniXUiKey: '140', miniYUiKey: '90'},
      );
      calls.clear();

      await _pressCtrlM(tester);
      expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);
      expect(find.byType(DesktopTopNav), findsNothing);
      expect(find.text('One'), findsOneWidget);
      expect(find.text('Artist'), findsOneWidget);
      final MethodCall enter = calls.firstWhere(
        (MethodCall call) => call.method == 'enterMiniMode',
      );
      expect(enter.arguments, <String, Object?>{
        'x': 140,
        'y': 90,
        'width': 380,
        'height': 148,
      });

      await _pressCtrlM(tester);
      expect(find.byType(DesktopMiniPlayerSurface), findsNothing);
      expect(find.byType(DesktopTopNav), findsOneWidget);
      expect(
        calls.where((MethodCall call) => call.method == 'exitMiniMode'),
        hasLength(1),
      );
      expect(bridge.uiStateStore[miniXUiKey], '120');
    });

    testWidgets('Esc exits mini mode', (WidgetTester tester) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      await _enterMini(tester);
      expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);

      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();

      expect(find.byType(DesktopMiniPlayerSurface), findsNothing);
      expect(
        calls.where((MethodCall call) => call.method == 'exitMiniMode'),
        hasLength(1),
      );
    });

    testWidgets('"Open Azurose" exits mini mode', (WidgetTester tester) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      await _enterMini(tester);

      await tester.tap(find.byTooltip('Open Azurose'));
      await tester.pumpAndSettle();

      expect(find.byType(DesktopMiniPlayerSurface), findsNothing);
      expect(
        calls.where((MethodCall call) => call.method == 'exitMiniMode'),
        hasLength(1),
      );
    });

    testWidgets('the player overflow menu opens the mini player', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      await pumpApp(tester, size: const Size(900, 800), snapshot: _playing());
      calls.clear();

      await tester.tap(find.byIcon(AzuroseIcons.moreVert));
      await tester.pumpAndSettle();
      expect(find.text('Mini player'), findsOneWidget);
      await tester.tap(find.text('Mini player'));
      await tester.pumpAndSettle();

      expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);
      expect(
        calls.where((MethodCall call) => call.method == 'enterMiniMode'),
        hasLength(1),
      );
    });

    testWidgets('the Close button restores geometry then runs close-to-tray', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(
          current: testTrack,
          playing: true,
          durationS: 240,
          queue: _queue,
          platform: const PlatformState(trayAvailable: true),
        ),
      );
      bridge.appSettings = AppSettings.defaults().copyWith(
        minimizeToTray: true,
      );
      await _enterMini(tester);
      calls.clear();

      await tester.tap(find.byTooltip('Close'));
      await tester.pumpAndSettle();

      expect(
        calls.map((MethodCall call) => call.method),
        containsAllInOrder(<String>['exitMiniMode', 'hideWindow']),
      );
      expect(find.byType(DesktopMiniPlayerSurface), findsNothing);
      expect(_calls(bridge, 'shutdown'), isEmpty);
    });

    testWidgets('dragging the surface calls startMove', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = _mockWindowChannel(tester);
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      await _enterMini(tester);
      await _resizeTo(tester, const Size(380, 148));
      calls.clear();

      await tester.dragFrom(const Offset(4, 4), const Offset(40, 12));
      await tester.pumpAndSettle();

      final MethodCall move = calls.firstWhere(
        (MethodCall call) => call.method == 'startMove',
      );
      expect(move.arguments, containsPair('button', 1));
    });
  });

  group('mini-player surface', () {
    testWidgets('playing transport, favorite and position work', (
      WidgetTester tester,
    ) async {
      _mockWindowChannel(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
      );
      await _enterMini(tester);

      expect(find.byType(SeekBar), findsOneWidget);
      expect(find.text('0:40'), findsOneWidget);
      expect(find.text('-3:20'), findsOneWidget);

      await tester.tap(find.byTooltip('Pause (Space)'));
      await tester.tap(find.byTooltip('Next (Ctrl+→)'));
      await tester.tap(find.byTooltip('Previous (Ctrl+←)'));
      await tester.tap(find.byTooltip('Add to favorites'));
      await tester.pumpAndSettle();

      expect(_calls(bridge, 'togglePlayPause'), hasLength(1));
      expect(_calls(bridge, 'next'), hasLength(1));
      expect(_calls(bridge, 'previous'), hasLength(1));
      expect(_calls(bridge, 'toggleLikeTracks'), hasLength(1));

      containerOf(tester).read(playbackPositionProvider).value = 100;
      await tester.pump();
      expect(find.text('1:40'), findsOneWidget);
    });

    for (final Size size in const <Size>[Size(340, 128), Size(380, 148)]) {
      testWidgets(
        'playing layout fits ${size.width.toInt()}x${size.height.toInt()}',
        (WidgetTester tester) async {
          _mockWindowChannel(tester);
          await pumpApp(
            tester,
            size: const Size(1000, 800),
            snapshot: _playing(),
          );
          await _enterMini(tester);
          await _resizeTo(tester, size);

          expect(tester.takeException(), isNull);
          expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);
          expect(find.text('One'), findsOneWidget);
          expect(find.text('Artist'), findsOneWidget);
        },
      );

      testWidgets(
        'empty layout fits ${size.width.toInt()}x${size.height.toInt()}',
        (WidgetTester tester) async {
          _mockWindowChannel(tester);
          await pumpApp(tester, size: const Size(1000, 800));
          await _enterMini(tester);
          await _resizeTo(tester, size);

          expect(tester.takeException(), isNull);
          expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);
          expect(find.text('Nothing playing'), findsOneWidget);
          expect(find.text('Azurose Mini'), findsOneWidget);
          expect(find.byTooltip('Play (Space)'), findsOneWidget);
        },
      );
    }

    testWidgets('wide desktop title bar exposes Mini player', (
      WidgetTester tester,
    ) async {
      _mockWindowChannel(tester);
      await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _playing(),
      );
      final Finder titleMini = find.byTooltip('Mini player (Ctrl+M)');
      expect(titleMini, findsOneWidget);
      await tester.tap(titleMini);
      await tester.pumpAndSettle();
      expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);
    });

    testWidgets('non-desktop overflow menu hides Mini player', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(800, 800),
        snapshot: _playing(),
        capabilities: const PlatformCapabilities(HostOs.android),
      );
      await tester.tap(find.byTooltip('More options').last);
      await tester.pumpAndSettle();
      expect(find.text('Mini player'), findsNothing);
    });

    testWidgets(
      'enter does not switch to mini surface when runner refuses enterMiniMode',
      (WidgetTester tester) async {
        tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          _windowChannel,
          (MethodCall call) async =>
              call.method == 'enterMiniMode' ? false : null,
        );
        addTearDown(
          () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
            _windowChannel,
            null,
          ),
        );
        await pumpApp(
          tester,
          size: const Size(1000, 800),
          snapshot: _playing(),
        );
        await _enterMini(tester);
        expect(containerOf(tester).read(miniPlayerModeProvider), isFalse);
        expect(find.byType(DesktopMiniPlayerSurface), findsNothing);
      },
    );

    testWidgets('non-mini shortcuts stay inert inside mini mode', (
      WidgetTester tester,
    ) async {
      _mockWindowChannel(tester);
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
      );
      await _enterMini(tester);
      await _resizeTo(tester, const Size(380, 148));

      await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
      await tester.pumpAndSettle();
      expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);

      await _resizeTo(tester, const Size(1000, 800));
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();
      expect(containerOf(tester).read(miniPlayerModeProvider), isFalse);
    });

    testWidgets('entering mini mode pops pushed /player route', (
      WidgetTester tester,
    ) async {
      _mockWindowChannel(tester);
      await pumpApp(
        tester,
        size: const Size(700, 800),
        snapshot: _playing(),
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
      await tester.pumpAndSettle();
      await _enterMini(tester);
      expect(find.byType(DesktopMiniPlayerSurface), findsOneWidget);
    });

    testWidgets('Ctrl+M and enter() stay inert on /welcome onboarding', (
      WidgetTester tester,
    ) async {
      _mockWindowChannel(tester);
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
      );
      await _pressCtrlM(tester);
      expect(containerOf(tester).read(miniPlayerModeProvider), isFalse);
      expect(find.byType(DesktopMiniPlayerSurface), findsNothing);
    });

    testWidgets(
      'Ctrl+Q awaits exitMiniMode and ui.mini_x/y persistence before shutdown',
      (WidgetTester tester) async {
        _mockWindowChannel(tester, exitX: 222, exitY: 111);
        final FakeBridge bridge = await pumpApp(
          tester,
          size: const Size(1000, 800),
          snapshot: _playing(),
        );
        await _enterMini(tester);

        final Completer<void> saveGate = Completer<void>();
        bridge.setUiStateGates.add(saveGate);

        // Rapid double Ctrl+Q: second press must not bypass the pending save.
        await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.keyQ);
        await tester.sendKeyEvent(LogicalKeyboardKey.keyQ);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
        await tester.pump();
        await tester.pump();

        expect(_calls(bridge, 'shutdown'), isEmpty);

        saveGate.complete();
        await tester.pumpAndSettle();

        expect(bridge.uiStateStore[miniXUiKey], '222');
        expect(bridge.uiStateStore[miniYUiKey], '111');
        expect(_calls(bridge, 'shutdown'), hasLength(1));
      },
    );
  });
}
