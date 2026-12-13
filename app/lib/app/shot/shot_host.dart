/// The `AZUROSE_SHOT` screenshot mode (WP4.5), replacing the iced `devshot.rs` harness.
///
/// `main.dart` only builds this widget when `AZUROSE_SHOT` is set, so the normal app pays one
/// environment lookup and one null check, and gets no extra `RepaintBoundary` and no listener.
/// In shot mode this host wraps the real app in one boundary and:
///
/// 1. waits for the first library snapshot (`libraryMeta.generation > 0`, or a timeout),
/// 2. walks the steps, driving the same router and controllers a user would,
/// 3. lets each step settle (its `@ms`, else [ShotPlan.defaultSettle]) and captures the whole
///    window through `RenderRepaintBoundary.toImage` to `<dir>/<n>-<step>.png`,
/// 4. asks the bridge to shut down. The app's own `AppShutdownObserver` then waits for
///    `ShutdownComplete` (the engine writes the session and listens) and quits the GTK app, so
///    the run follows the same orderly shutdown as the window close button.
///
/// A step that cannot run (unknown in the parser, or no album for `detail`) fails loudly: the
/// error is printed and the process exits non-zero instead of saving a misleading picture.
library;

import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:azurose/app/app.dart';
import 'package:azurose/app/router.dart';
import 'package:azurose/app/shot/shot_plan.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/search/search.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// The shot-mode root: the real app inside one screenshot boundary.
class ShotHost extends ConsumerStatefulWidget {
  const ShotHost({required this.plan, required this.themeSetup, super.key});

  /// The parsed `AZUROSE_SHOT*` configuration.
  final ShotPlan plan;

  /// The theme inputs read at bootstrap; `light` and `dark` steps replace the preference.
  final ThemeSetup themeSetup;

  @override
  ConsumerState<ShotHost> createState() => _ShotHostState();
}

class _ShotHostState extends ConsumerState<ShotHost> {
  /// How long shot mode waits for the engine's first library snapshot.
  static const Duration _libraryTimeout = Duration(seconds: 20);

  /// How long the harness waits for `ShutdownComplete` before forcing the exit.
  static const Duration _shutdownTimeout = Duration(seconds: 10);

  final GlobalKey _boundaryKey = GlobalKey(debugLabel: 'azurose-shot');
  late ThemeSetup _themeSetup = widget.themeSetup;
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
        await _apply(step);
        await Future<void>.delayed(ShotPlan.settleFor(step));
        await _capture(i + 1, step);
      }
      await _shutdown();
    } on Object catch (error, stackTrace) {
      stderr.writeln('Azurose shot harness failed: $error\n$stackTrace');
      // Still ask the engine to stop so the next run starts from a written session where
      // possible; the non-zero exit is what marks the run as failed.
      try {
        await ref.read(bridgeProvider).shutdown();
      } on Object {
        // Already gone; the exit below is what matters.
      }
      exit(1);
    }
  }

  /// Waits for the attach snapshot that carries a loaded library (generation > 0).
  Future<void> _waitForLibrary() async {
    if (_generation > 0) {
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
      await ready.future.timeout(
        _libraryTimeout,
        onTimeout: () {
          stderr.writeln(
            'Azurose shot: no library snapshot after '
            '${_libraryTimeout.inSeconds} s; capturing the current state',
          );
        },
      );
    } finally {
      subscription.close();
    }
  }

  int get _generation =>
      ref.read(projectionProvider).snapshot?.libraryMeta.generation ?? 0;

  GoRouter get _router => ref.read(routerProvider);

  Future<void> _apply(ShotStep step) async {
    switch (step.name) {
      case 'lib':
        _router.go(LibraryRoutes.library);
      case 'detail':
        _router.go(LibraryRoutes.album(await _firstAlbumKey()));
      case 'back':
        if (_router.canPop()) {
          _router.pop();
        } else {
          _router.go(LibraryRoutes.library);
        }
      case 'play':
        await ref
            .read(libraryPlaybackProvider)
            .playAlbum(await _firstAlbumKey());
      case 'toggle':
        await ref.read(playerControllerProvider).togglePlayPause();
      case 'next':
        await ref.read(playerControllerProvider).next();
      case 'search':
        _router.go(SearchRoutes.search);
      case 'light':
        setState(() => _themeSetup = _withScheme(ColorSchemePreference.light));
      case 'dark':
        setState(() => _themeSetup = _withScheme(ColorSchemePreference.dark));
      default:
        // parseShotSteps rejects unknowns first; this keeps a future step from becoming a no-op.
        throw StateError('unknown shot step "${step.name}"');
    }
  }

  ThemeSetup _withScheme(ColorSchemePreference scheme) => ThemeSetup(
    seed: widget.themeSetup.seed,
    accentFromCover: widget.themeSetup.accentFromCover,
    colorScheme: scheme,
  );

  /// The first album, from the same paged provider the grid renders.
  Future<String> _firstAlbumKey() async {
    final AlbumsState state = await ref
        .read(albumsProvider.future)
        .timeout(_libraryTimeout);
    if (state.albums.isEmpty) {
      throw StateError(
        'step needs an album, but the seeded library is empty (AZUROSE_APPDIR)',
      );
    }
    return state.albums.first.key;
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
    final ui.Image image = await renderObject.toImage(
      pixelRatio: view.devicePixelRatio,
    );
    try {
      final ByteData? data = await image.toByteData(
        format: ui.ImageByteFormat.png,
      );
      if (data == null) {
        throw StateError('the screenshot could not be encoded as PNG');
      }
      final File file = File(_pathFor(index, step.name));
      await file.writeAsBytes(
        data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
        flush: true,
      );
      debugPrint('Azurose shot: wrote ${file.path}');
    } finally {
      image.dispose();
    }
  }

  String _pathFor(int index, String name) {
    final String directory = widget.plan.directory;
    final String trimmed = directory.endsWith('/')
        ? directory.substring(0, directory.length - 1)
        : directory;
    return '$trimmed/$index-$name.png';
  }

  /// Asks the engine for the same clean shutdown the close button triggers.
  Future<void> _shutdown() async {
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
      await ref.read(bridgeProvider).shutdown();
      await stopped.future.timeout(
        _shutdownTimeout,
        onTimeout: () {
          stderr.writeln(
            'Azurose shot: no ShutdownComplete after '
            '${_shutdownTimeout.inSeconds} s; forcing the exit',
          );
          // The observer never saw a clean stop, so quit through the embedder anyway.
          unawaited(SystemNavigator.pop());
          exitCode = 1;
        },
      );
    } finally {
      subscription.close();
    }
  }
}
