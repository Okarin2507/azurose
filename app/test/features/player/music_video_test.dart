/// WP10.4: full-player music-video lifecycle, Cover/Video toggle, native texture
/// attach/detach discipline and cover/loading fallbacks.
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/video_texture_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_video_layout.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_glass_tabs.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_header.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/music_video_surface.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const MethodChannel _videoChannel = MethodChannel('dev.okarin.azurose/video');

AppSnapshot _snapshot({YtmVideoInfo video = YtmVideoInfo.none}) => testSnapshot(
  current: testTrack,
  playing: true,
  positionS: 15,
  durationS: 240,
  ytmVideo: video,
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

Future<void> _openWideLayer(WidgetTester tester) async {
  containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
  await tester.pumpAndSettle();
}

/// Opening while the player shows a loading spinner: pump frames instead of settling
/// (an indeterminate progress indicator animates forever).
Future<void> _openWideLayerWhileLoading(WidgetTester tester) async {
  containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 50));
}

void main() {
  testWidgets(
    'full player open/close drives ytmSetVideoView on wide and compact',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _snapshot(),
      );
      expect(_calls(bridge, 'ytmSetVideoView'), isEmpty);
      await _openWideLayer(tester);
      expect(
        _calls(bridge, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
        <Object?>[true],
      );
      containerOf(tester).read(fullPlayerProvider.notifier).closeLayer();
      await tester.pumpAndSettle();
      expect(
        _calls(bridge, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
        <Object?>[true, false],
      );

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pumpAndSettle();
      final FakeBridge compact = await pumpApp(
        tester,
        size: const Size(400, 800),
        snapshot: _snapshot(),
      );
      containerOf(tester).read(routerProvider).go(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsOneWidget);
      expect(
        _calls(compact, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
        <Object?>[true],
      );
      await tester.tap(find.byTooltip('Close full player (Esc)'));
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsNothing);
      expect(
        _calls(compact, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
        <Object?>[true, false],
      );
    },
  );

  testWidgets('Cover | Video toggle appears only when ytmVideo is available', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _snapshot(),
    );
    await _openWideLayer(tester);
    expect(find.byType(MusicVideoSurface), findsNothing);
    expect(find.byType(SegmentedButton<bool>), findsNothing);
    expect(find.byType(FullPlayerCover), findsOneWidget);

    const YtmVideoInfo available = YtmVideoInfo(
      key: 'ytm:one',
      available: true,
      shown: false,
      aspect: 16 / 9,
    );
    bridge.emit(const ProjectionEvent(seq: 2, ytmVideo: available));
    await tester.pumpAndSettle();
    // Cover mode keeps the cover art unobstructed and places Cover | Video in the header.
    expect(find.byType(FullPlayerCover), findsOneWidget);
    expect(find.byType(FullPlayerVideoLayout), findsNothing);
    final Finder toggle = find.descendant(
      of: find.byType(FullPlayerHeader),
      matching: find.byType(SegmentedButton<bool>),
    );
    expect(toggle, findsOneWidget);
    final Finder videoButton = find.descendant(
      of: toggle,
      matching: find.text('Video'),
    );
    await tester.tap(videoButton);
    await tester.pumpAndSettle();
    expect(
      _calls(bridge, 'ytmSetVideoActive').map((BridgeCall c) => c.argument),
      <Object?>[true],
    );

    // The Rust side then shows the video: switches into dedicated FullPlayerVideoLayout
    // with the Lyrics & Queue Cinema-mode toggle in the header.
    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        ytmVideo: YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          aspect: 16 / 9,
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerVideoLayout), findsOneWidget);
    expect(find.byType(FullPlayerGlassTabs), findsOneWidget);
    await tester.tap(find.byTooltip('Hide lyrics & queue (T)'));
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerGlassTabs), findsNothing);
    await tester.tap(find.byTooltip('Show lyrics & queue (T)'));
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerGlassTabs), findsOneWidget);

    await tester.tap(find.descendant(of: toggle, matching: find.text('Cover')));
    await tester.pumpAndSettle();
    expect(
      _calls(bridge, 'ytmSetVideoActive').map((BridgeCall c) => c.argument),
      <Object?>[true, false],
    );
  });

  testWidgets('texture attaches, sizes and detaches only while shown', (
    WidgetTester tester,
  ) async {
    final List<MethodCall> videoCalls = <MethodCall>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      _videoChannel,
      (MethodCall call) async {
        videoCalls.add(call);
        if (call.method == 'attach') {
          return 7;
        }
        return null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _videoChannel,
        null,
      ),
    );

    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _snapshot(
        video: const YtmVideoInfo(key: 'ytm:one', available: true),
      ),
    );
    await _openWideLayer(tester);
    expect(
      videoCalls.where((MethodCall call) => call.method == 'attach'),
      isEmpty,
    );
    expect(find.byType(Texture), findsNothing);
    expect(find.byType(CoverImage), findsOneWidget);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        ytmVideo: YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          aspect: 16 / 9,
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(
      videoCalls.where((MethodCall call) => call.method == 'attach'),
      hasLength(1),
    );
    final Texture texture = tester.widget<Texture>(find.byType(Texture));
    expect(texture.textureId, 7);
    final List<MethodCall> sizes = videoCalls
        .where((MethodCall call) => call.method == 'setSize')
        .toList();
    expect(sizes, isNotEmpty);
    final Map<Object?, Object?> args =
        sizes.last.arguments as Map<Object?, Object?>;
    expect((args['width'] as int) > 0, isTrue);
    expect((args['height'] as int) > 0, isTrue);
    expect(
      videoCalls.where((MethodCall call) => call.method == 'detach'),
      isEmpty,
    );

    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        ytmVideo: YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: false,
          aspect: 16 / 9,
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(Texture), findsNothing);
    expect(find.byType(CoverImage), findsOneWidget);
    expect(
      videoCalls.where((MethodCall call) => call.method == 'detach'),
      hasLength(1),
    );
  });

  testWidgets('closing the full player detaches an attached texture', (
    WidgetTester tester,
  ) async {
    final List<MethodCall> videoCalls = <MethodCall>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      _videoChannel,
      (MethodCall call) async {
        videoCalls.add(call);
        return call.method == 'attach' ? 11 : null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _videoChannel,
        null,
      ),
    );
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _snapshot(
        video: const YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          aspect: 16 / 9,
        ),
      ),
    );
    await _openWideLayer(tester);
    expect(find.byType(Texture), findsOneWidget);
    containerOf(tester).read(fullPlayerProvider.notifier).closeLayer();
    await tester.pumpAndSettle();
    expect(
      videoCalls.where((MethodCall call) => call.method == 'detach'),
      hasLength(1),
    );
    expect(
      _calls(bridge, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
      <Object?>[true, false],
    );
  });

  testWidgets('rapid close and reopen keeps the reopened video view alive', (
    WidgetTester tester,
  ) async {
    final List<MethodCall> videoCalls = <MethodCall>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      _videoChannel,
      (MethodCall call) async {
        videoCalls.add(call);
        return call.method == 'attach' ? 13 : null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _videoChannel,
        null,
      ),
    );
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _snapshot(
        video: const YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          aspect: 16 / 9,
        ),
      ),
    );
    final VideoTextureController controller = containerOf(tester)
        .read(videoTextureControllerProvider.notifier);
    await controller.openView();
    await tester.pumpAndSettle();
    expect(
      videoCalls.where((MethodCall call) => call.method == 'attach'),
      hasLength(1),
    );

    // closeView yields one microtask before detaching; reopening in that window
    // must cancel the teardown instead of stopping the new view.
    final Future<void> closing = controller.closeView();
    final Future<void> reopening = controller.openView();
    await Future.wait(<Future<void>>[closing, reopening]);
    await tester.pumpAndSettle();

    expect(
      videoCalls.where((MethodCall call) => call.method == 'detach'),
      isEmpty,
    );
    expect(
      _calls(bridge, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
      <Object?>[true, true],
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('late shown event after closing never re-attaches the texture', (
    WidgetTester tester,
  ) async {
    final List<MethodCall> videoCalls = <MethodCall>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      _videoChannel,
      (MethodCall call) async {
        videoCalls.add(call);
        return call.method == 'attach' ? 17 : null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _videoChannel,
        null,
      ),
    );
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _snapshot(
        video: const YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          aspect: 16 / 9,
        ),
      ),
    );
    await _openWideLayer(tester);
    expect(find.byType(Texture), findsOneWidget);
    expect(
      videoCalls.where((MethodCall call) => call.method == 'attach'),
      hasLength(1),
    );
    containerOf(tester).read(fullPlayerProvider.notifier).closeLayer();
    await tester.pumpAndSettle();
    expect(find.byType(Texture), findsNothing);
    expect(
      videoCalls.where((MethodCall call) => call.method == 'detach'),
      hasLength(1),
    );

    // A queued shown=true event arriving after closeView must not restart the
    // texture or its frame pump while the full player is closed.
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        ytmVideo: YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          aspect: 16 / 9,
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(
      videoCalls.where((MethodCall call) => call.method == 'attach'),
      hasLength(1),
    );
    expect(find.byType(Texture), findsNothing);
    expect(
      _calls(bridge, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
      <Object?>[true, false],
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('loading overlay and cover fallback when attach returns null', (
    WidgetTester tester,
  ) async {
    final List<MethodCall> videoCalls = <MethodCall>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      _videoChannel,
      (MethodCall call) async {
        videoCalls.add(call);
        return null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _videoChannel,
        null,
      ),
    );
    await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _snapshot(
        video: const YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          loading: true,
          aspect: 16 / 9,
        ),
      ),
    );
    await _openWideLayerWhileLoading(tester);
    expect(find.byType(Texture), findsNothing);
    expect(find.byType(CoverImage), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(MusicVideoSurface),
        matching: find.byType(CircularProgressIndicator),
      ),
      findsOneWidget,
    );
    expect(
      videoCalls.where((MethodCall call) => call.method == 'attach'),
      hasLength(1),
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('missing video plugin falls back to the cover without throwing', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _snapshot(
        video: const YtmVideoInfo(
          key: 'ytm:one',
          available: true,
          shown: true,
          aspect: 16 / 9,
        ),
      ),
    );
    await _openWideLayer(tester);
    expect(find.byType(Texture), findsNothing);
    expect(find.byType(CoverImage), findsOneWidget);
    expect(
      _calls(bridge, 'ytmSetVideoView').map((BridgeCall c) => c.argument),
      <Object?>[true],
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('local tracks never touch the video texture channel', (
    WidgetTester tester,
  ) async {
    final List<MethodCall> videoCalls = <MethodCall>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      _videoChannel,
      (MethodCall call) async {
        videoCalls.add(call);
        return 3;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _videoChannel,
        null,
      ),
    );
    await pumpApp(tester, size: const Size(400, 800), snapshot: _snapshot());
    containerOf(tester).read(routerProvider).go(PlayerRoutes.fullPlayer);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);
    expect(videoCalls, isEmpty);
    expect(find.byType(FullPlayerCover), findsOneWidget);
  });

  testWidgets(
    'frame metrics hysteresis ignores minor rounding jitter and setSize quantizes to 8px',
    (WidgetTester tester) async {
      final List<MethodCall> videoCalls = <MethodCall>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        _videoChannel,
        (MethodCall call) async {
          videoCalls.add(call);
          return call.method == 'attach' ? 21 : null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          _videoChannel,
          null,
        ),
      );
      await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _snapshot(
          video: const YtmVideoInfo(
            key: 'ytm:one',
            available: true,
            shown: true,
            aspect: 16 / 9,
          ),
        ),
      );
      await _openWideLayer(tester);
      final VideoFrameMetricsNotifier metrics = containerOf(tester)
          .read(videoFrameMetricsProvider.notifier);
      metrics.update(900, 376, hasFrame: true, aspect: 2.39);
      expect(
        containerOf(tester).read(videoFrameMetricsProvider).aspect,
        closeTo(2.39, 1e-6),
      );
      // Sub-1.5% jitter is ignored so layout cannot enter a resize loop.
      metrics.update(898, 376, hasFrame: true, aspect: 2.40);
      expect(
        containerOf(tester).read(videoFrameMetricsProvider).aspect,
        closeTo(2.39, 1e-6),
      );
      // Genuine aspect change (>1.5%) updates cleanly.
      metrics.update(900, 506, hasFrame: true, aspect: 16 / 9);
      expect(
        containerOf(tester).read(videoFrameMetricsProvider).aspect,
        closeTo(16 / 9, 1e-6),
      );

      videoCalls.clear();
      final VideoTextureController controller = containerOf(tester)
          .read(videoTextureControllerProvider.notifier);
      await controller.setSize(641, 361);
      await controller.setSize(643, 362);
      final List<MethodCall> sizeCalls = videoCalls
          .where((MethodCall c) => c.method == 'setSize')
          .toList();
      expect(sizeCalls, hasLength(1));
      final Map<Object?, Object?> args =
          sizeCalls.single.arguments as Map<Object?, Object?>;
      expect(args['width'], 640);
      expect(args['height'], 360);
    },
  );
}
