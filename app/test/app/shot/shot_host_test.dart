/// ShotHost tests (WP4.5): the exit path, the single clean shutdown and the failure cases, with
/// an injected exit so a test run cannot kill the test process.
library;

import 'dart:io';
import 'dart:typed_data';

import 'package:azurose/app/shot/shot_host.dart';
import 'package:azurose/app/shot/shot_plan.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

void main() {
  late Directory directory;

  setUp(() {
    directory = Directory.systemTemp.createTempSync('azurose-shot-test');
  });
  tearDown(() {
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  Future<({FakeBridge bridge, List<int> exits, List<String> pngs})> pumpShot(
    WidgetTester tester, {
    required List<ShotStep> steps,
    required AppSnapshot snapshot,
    List<AlbumSummary> albums = const <AlbumSummary>[],
    Duration libraryTimeout = const Duration(milliseconds: 100),
    bool emitShutdownComplete = true,
  }) async {
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(1000, 800);
    addTearDown(tester.view.reset);

    final FakeBridge bridge = FakeBridge(
      currentSnapshot: snapshot,
      albums: albums,
    )..emitShutdownComplete = emitShutdownComplete;
    addTearDown(bridge.dispose);
    final List<int> exits = <int>[];
    final List<String> pngs = <String>[];
    await tester.pumpWidget(
      ProviderScope(
        overrides: [bridgeProvider.overrideWithValue(bridge)],
        child: ShotHost(
          plan: ShotPlan(directory: directory.path, steps: steps),
          themeSetup: testTheme,
          exitProcess: exits.add,
          pngSink: (String path, ByteData png) async {
            pngs.add(path);
          },
          capturePng:
              (RenderRepaintBoundary boundary, double pixelRatio) async {
                return ByteData(8);
              },
          libraryTimeout: libraryTimeout,
          shutdownTimeout: const Duration(milliseconds: 100),
        ),
      ),
    );

    // Drive the snapshot stream, the step, the capture and the bounded shutdown.
    for (int i = 0; i < 20; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
    await tester.pumpAndSettle();
    return (bridge: bridge, exits: exits, pngs: pngs);
  }

  testWidgets('a normal run captures once and shuts down exactly once', (
    WidgetTester tester,
  ) async {
    final ({FakeBridge bridge, List<int> exits, List<String> pngs}) result =
        await pumpShot(
          tester,
          steps: <ShotStep>[const ShotStep('lib', settle: Duration.zero)],
          snapshot: testSnapshot(libraryGeneration: 1, albumCount: 1),
          albums: const <AlbumSummary>[testAlbum],
        );

    expect(result.exits, isEmpty);
    expect(result.pngs, <String>['${directory.path}/1-lib.png']);
    expect(
      result.bridge.calls
          .where((BridgeCall call) => call.name == 'shutdown')
          .length,
      1,
    );
  });

  testWidgets('a step that cannot run exits non-zero after the shutdown', (
    WidgetTester tester,
  ) async {
    final ({FakeBridge bridge, List<int> exits, List<String> pngs}) result =
        await pumpShot(
          tester,
          steps: <ShotStep>[const ShotStep('detail', settle: Duration.zero)],
          // Generation 1 with no rows: `detail` cannot find an album.
          snapshot: testSnapshot(libraryGeneration: 1),
        );

    expect(result.exits, <int>[1]);
    expect(result.pngs, isEmpty);
    expect(
      result.bridge.calls
          .where((BridgeCall call) => call.name == 'shutdown')
          .length,
      1,
      reason: 'the session is saved even on a failed step',
    );
  });

  testWidgets('a library-load timeout fails the run', (
    WidgetTester tester,
  ) async {
    final ({FakeBridge bridge, List<int> exits, List<String> pngs}) result =
        await pumpShot(
          tester,
          steps: <ShotStep>[const ShotStep('lib', settle: Duration.zero)],
          // Generation 0 is the attach snapshot: no library ever loads.
          snapshot: testSnapshot(libraryGeneration: 0),
          libraryTimeout: const Duration(milliseconds: 50),
        );

    expect(result.exits, <int>[1]);
    expect(result.pngs, isEmpty);
    expect(
      result.bridge.calls
          .where((BridgeCall call) => call.name == 'shutdown')
          .length,
      1,
    );
  });

  testWidgets('a missing ShutdownComplete is a failed run, not exit 0', (
    WidgetTester tester,
  ) async {
    final ({FakeBridge bridge, List<int> exits, List<String> pngs}) result =
        await pumpShot(
          tester,
          steps: <ShotStep>[const ShotStep('lib', settle: Duration.zero)],
          snapshot: testSnapshot(libraryGeneration: 1, albumCount: 1),
          albums: const <AlbumSummary>[testAlbum],
          emitShutdownComplete: false,
        );

    expect(result.exits, <int>[1]);
    expect(result.pngs, hasLength(1));
    expect(
      result.bridge.calls
          .where((BridgeCall call) => call.name == 'shutdown')
          .length,
      1,
    );
  });

  testWidgets('the WP5.1 shell steps capture the pane states', (
    WidgetTester tester,
  ) async {
    final ({FakeBridge bridge, List<int> exits, List<String> pngs}) result =
        await pumpShot(
          tester,
          steps: <ShotStep>[
            const ShotStep('lib', settle: Duration.zero),
            const ShotStep('pane', settle: Duration.zero),
            const ShotStep('pane-lyrics', settle: Duration.zero),
            const ShotStep('player', settle: Duration.zero),
          ],
          snapshot: testSnapshot(libraryGeneration: 1, albumCount: 1),
          albums: const <AlbumSummary>[testAlbum],
        );

    expect(result.exits, isEmpty);
    expect(result.pngs, <String>[
      '${directory.path}/1-lib.png',
      '${directory.path}/2-pane.png',
      '${directory.path}/3-pane-lyrics.png',
      '${directory.path}/4-player.png',
    ]);
  });

  testWidgets('a swallowed play command fails instead of saving a blank bar', (
    WidgetTester tester,
  ) async {
    final ({FakeBridge bridge, List<int> exits, List<String> pngs}) result =
        await pumpShot(
          tester,
          steps: <ShotStep>[const ShotStep('play', settle: Duration.zero)],
          snapshot: testSnapshot(libraryGeneration: 1, albumCount: 1),
          albums: const <AlbumSummary>[testAlbum],
        );

    expect(result.exits, <int>[1]);
    expect(result.pngs, isEmpty);
  });
}
