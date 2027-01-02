/// The `AZUROSE_SHOT` screenshot mode (WP4.5), replacing the iced `devshot.rs` harness.
///
/// `main.dart` only builds this widget when `AZUROSE_SHOT` is set, so the normal app pays one
/// environment lookup and one null check, and gets no extra `RepaintBoundary` and no listener.
/// In shot mode this host wraps the real app in one boundary and:
///
/// 1. waits for the first library snapshot (`libraryMeta.generation > 0`) and fails the run when
///    it never arrives,
/// 2. walks the steps, driving the same router and controllers a user would,
/// 3. lets each step settle (its `@ms`, else [ShotPlan.defaultSettle]), verifies the step had its
///    promised effect, and captures the whole window through `RenderRepaintBoundary.toImage` to
///    `<dir>/<n>-<step>.png`,
/// 4. asks the bridge to shut down and waits (bounded) for `ShutdownComplete`, which is what
///    writes the session and listens. The app's `AppShutdownObserver` quits the GTK app on the
///    same event, so a successful run follows the window-close path.
///
/// A failed step still asks the engine to stop and waits for `ShutdownComplete` before exiting
/// non-zero, so the session is saved; the exit status is the one the process really returns.
/// `exitProcess` and `pngSink` are injectable for the widget tests, which must neither kill the
/// test runner nor touch the filesystem.
library;

import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:azurose/app/app.dart';
import 'package:azurose/app/shot/shot_driver.dart';
import 'package:azurose/app/shot/shot_plan.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The shot-mode root: the real app inside one screenshot boundary.
class ShotHost extends ConsumerStatefulWidget {
  const ShotHost({
    required this.plan,
    required this.themeSetup,
    this.exitProcess,
    this.pngSink,
    this.capturePng,
    this.libraryTimeout = const Duration(seconds: 20),
    this.shutdownTimeout = const Duration(seconds: 10),
    super.key,
  });

  /// The parsed `AZUROSE_SHOT*` configuration.
  final ShotPlan plan;

  /// The theme inputs read at bootstrap; `light` and `dark` steps replace the preference.
  final ThemeSetup themeSetup;

  /// Test hook: replaces `dart:io`'s `exit` so a widget test survives a failure run.
  final void Function(int status)? exitProcess;

  /// Test hook: receives `(path, PNG)` instead of writing it to disk.
  final Future<void> Function(String path, ByteData png)? pngSink;

  /// Test hook: replaces the `toImage` capture (which needs a real raster thread).
  final Future<ByteData?> Function(
    RenderRepaintBoundary boundary,
    double pixelRatio,
  )?
  capturePng;

  /// How long shot mode waits for the engine's first library snapshot.
  final Duration libraryTimeout;

  /// How long the harness waits for `ShutdownComplete` before forcing the exit.
  final Duration shutdownTimeout;

  @override
  ConsumerState<ShotHost> createState() => _ShotHostState();
}

class _ShotHostState extends ConsumerState<ShotHost> {
  final GlobalKey _boundaryKey = GlobalKey(debugLabel: 'azurose-shot');
  late ThemeSetup _themeSetup = widget.themeSetup;
  late final ShotDriver _driver = ShotDriver(ref);
  bool _loggedViewSize = false;

  @override
  void initState() {
    super.initState();
    // The harness is the app's outermost async driver; nothing awaits it but the process exit.
    unawaited(_run());
  }

  @override
  Widget build(BuildContext context) {
    return RepaintBoundary(
      key: _boundaryKey,
      child: AzuroseApp(themeSetup: _themeSetup),
    );
  }

  Future<void> _run() async {
    try {
      Directory(widget.plan.directory).createSync(recursive: true);
      await _waitForLibrary();
      for (int i = 0; i < widget.plan.steps.length; i++) {
        final ShotStep step = widget.plan.steps[i];
        final PlaybackState? before = _playback;
        await _driver.apply(step, widget.themeSetup, _setTheme);
        await Future<void>.delayed(ShotPlan.settleFor(step));
        _driver.verify(step, before);
        await _capture(i + 1, step);
      }
      if (!await _stopEngine()) {
        stderr.writeln(
          'Azurose shot: no ShutdownComplete after '
          '${widget.shutdownTimeout.inSeconds} s; exiting non-zero',
        );
        _exit(1);
      }
    } on Object catch (error, stackTrace) {
      stderr.writeln('Azurose shot harness failed: $error\n$stackTrace');
      // Keep the session: wait for the engine's shutdown, bounded, then exit at once. Waiting
      // longer would let AppShutdownObserver's SystemNavigator.pop win and the process would
      // report 0; the session file is already written by ShutdownComplete.
      await _stopEngine();
      _exit(1);
    }
  }

  void _setTheme(ThemeSetup theme) {
    if (mounted) {
      setState(() => _themeSetup = theme);
    }
  }

  PlaybackState? get _playback =>
      ref.read(projectionProvider).snapshot?.playback;

  /// Waits for the attach snapshot that carries a loaded library (generation > 0).
  Future<void> _waitForLibrary() async {
    if ((ref.read(projectionProvider).snapshot?.libraryMeta.generation ?? 0) >
        0) {
      return;
    }
    final Completer<void> ready = Completer<void>();
    final ProviderSubscription<ProjectionState> subscription = ref
        .listenManual<ProjectionState>(projectionProvider, (
          ProjectionState? previous,
          ProjectionState next,
        ) {
          if ((next.snapshot?.libraryMeta.generation ?? 0) > 0 &&
              !ready.isCompleted) {
            ready.complete();
          }
        }, fireImmediately: true);
    try {
      await ready.future.timeout(widget.libraryTimeout);
    } finally {
      subscription.close();
    }
  }

  Future<void> _capture(int index, ShotStep step) async {
    await WidgetsBinding.instance.endOfFrame;
    if (!mounted) {
      throw StateError('the shot host was unmounted before a capture');
    }
    final RenderObject? renderObject = _boundaryKey.currentContext
        ?.findRenderObject();
    if (renderObject is! RenderRepaintBoundary) {
      throw StateError('the root screenshot boundary is not mounted');
    }
    final ui.FlutterView view = View.of(context);
    if (!_loggedViewSize) {
      _loggedViewSize = true;
      debugPrint(
        'Azurose shot: window ${renderObject.size.width.round()}x'
        '${renderObject.size.height.round()} dp, dpr ${view.devicePixelRatio}',
      );
    }
    final ByteData? data;
    final Future<ByteData?> Function(RenderRepaintBoundary, double)? capture =
        widget.capturePng;
    if (capture != null) {
      data = await capture(renderObject, view.devicePixelRatio);
    } else {
      final ui.Image image = await renderObject.toImage(
        pixelRatio: view.devicePixelRatio,
      );
      try {
        data = await image.toByteData(format: ui.ImageByteFormat.png);
      } finally {
        image.dispose();
      }
    }
    if (data == null) {
      throw StateError('the screenshot could not be encoded as PNG');
    }
    final String path = _pathFor(index, step.name);
    final Future<void> Function(String, ByteData)? sink = widget.pngSink;
    if (sink != null) {
      await sink(path, data);
    } else {
      await File(path).writeAsBytes(
        data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
        flush: true,
      );
    }
    debugPrint('Azurose shot: wrote $path');
  }

  String _pathFor(int index, String name) {
    final String directory = widget.plan.directory;
    final String trimmed = directory.endsWith('/')
        ? directory.substring(0, directory.length - 1)
        : directory;
    return '$trimmed/$index-$name.png';
  }

  /// Sends the clean shutdown and waits bounded for `ShutdownComplete`.
  Future<bool> _stopEngine() async {
    final Completer<void> stopped = Completer<void>();
    final ProviderSubscription<ProjectionState> subscription = ref
        .listenManual<ProjectionState>(projectionProvider, (
          ProjectionState? previous,
          ProjectionState next,
        ) {
          if (next.engineStopped && !stopped.isCompleted) {
            stopped.complete();
          }
        }, fireImmediately: true);
    try {
      try {
        await ref
            .read(bridgeProvider)
            .shutdown()
            .timeout(const Duration(seconds: 5));
      } on Object catch (error) {
        stderr.writeln('Azurose shot: the shutdown command failed: $error');
      }
      try {
        await stopped.future.timeout(widget.shutdownTimeout);
        return true;
      } on TimeoutException {
        return false;
      }
    } finally {
      subscription.close();
    }
  }

  void _exit(int status) {
    final void Function(int)? injected = widget.exitProcess;
    if (injected != null) {
      injected(status);
      return;
    }
    exit(status);
  }
}
