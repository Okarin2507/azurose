/// Clean exit (WP4.2 B1/I1): window close, `WindowCommand(Quit)` and `ShutdownComplete`.
///
/// The Linux embedder turns the window's close button into `System.requestAppExit`; Flutter asks
/// `AppLifecycleListener.onExitRequested`, and this widget keeps the window up while the engine
/// flushes. A SIGTERM / SIGINT arrives instead as `WindowCommand(Quit)` followed by
/// `ShutdownComplete` from the engine's signal handler.
///
/// Both paths must wait for `ShutdownComplete`, never exit on the quit request alone: the
/// coordinator writes the session, listens and settings just before it emits that event. Exiting
/// earlier loses them and, because the single-instance lock lives until the process ends, leaves
/// the next launch thinking an instance is still running.
library;

import 'dart:async';
import 'dart:ui' show AppExitResponse;

import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Watches the projection store and turns engine shutdown signals into a clean process exit.
class AppShutdownObserver extends ConsumerStatefulWidget {
  const AppShutdownObserver({required this.child, super.key});

  final Widget child;

  @override
  ConsumerState<AppShutdownObserver> createState() =>
      _AppShutdownObserverState();
}

class _AppShutdownObserverState extends ConsumerState<AppShutdownObserver> {
  /// How long a close waits for the engine to finish before letting go anyway.
  static const Duration _shutdownTimeout = Duration(seconds: 3);

  /// A frame plus this much delay lets the compositor finish the raster triggered by
  /// `engineStopped` before GTK tears the GL view down. Quitting mid-raster segfaulted in
  /// libgallium; the wait took 12/12 SIGTERM runs from 8 crashes to 0 (I12).
  static const Duration _rasterSettle = Duration(milliseconds: 100);

  late final AppLifecycleListener _lifecycle;
  late final ProviderSubscription<ProjectionState> _projection;
  final Completer<void> _engineStopped = Completer<void>();

  Future<void>? _shutdownRequest;
  bool _closeInFlight = false;
  bool _exitSent = false;

  @override
  void initState() {
    super.initState();
    _lifecycle = AppLifecycleListener(onExitRequested: _onExitRequested);
    _projection = ref.listenManual<ProjectionState>(
      projectionProvider,
      _onProjection,
      fireImmediately: true,
    );
  }

  @override
  void dispose() {
    _projection.close();
    _lifecycle.dispose();
    super.dispose();
  }

  /// The window close button, via the embedder's cancelable `System.requestAppExit`.
  Future<AppExitResponse> _onExitRequested() async {
    _closeInFlight = true;
    await _stopEngineAndWait();
    // The engine has stopped (or the timeout expired): allow the embedder to quit.
    return AppExitResponse.exit;
  }

  /// `WindowCommand(Quit)`: SIGTERM/SIGINT, the tray or the media session asked to close.
  Future<void> _onQuitRequested() async {
    await _stopEngineAndWait();
    if (!_closeInFlight) {
      // No window close is waiting to return its own `exit`; quit here instead.
      await _quitApplication();
    }
  }

  void _onProjection(ProjectionState? previous, ProjectionState next) {
    if (next.engineStopped && !(previous?.engineStopped ?? false)) {
      if (!_engineStopped.isCompleted) {
        _engineStopped.complete();
      }
      // A window close is already waiting to answer `System.requestAppExit` itself. Anything
      // else (SIGTERM, tray, media session) exits here; a dropped `Quit` event still exits on
      // `ShutdownComplete`, which is the event that guarantees the files were written (B1).
      if (!_closeInFlight) {
        unawaited(_quitApplication());
      }
    }
    if (next.quitRequested && !(previous?.quitRequested ?? false)) {
      unawaited(_onQuitRequested());
    }
  }

  /// Sends `Engine::Shutdown` once, then waits for `ShutdownComplete` with a bounded timeout.
  Future<void> _stopEngineAndWait() async {
    await _stopEngine();
    if (_engineStopped.isCompleted) {
      return;
    }
    await _engineStopped.future.timeout(_shutdownTimeout, onTimeout: () {});
  }

  Future<void> _stopEngine() => _shutdownRequest ??= _requestShutdown();

  Future<void> _requestShutdown() async {
    try {
      await ref.read(bridgeProvider).shutdown();
    } on Object catch (error) {
      // Already closing (SIGTERM), or already stopped: either way the event stream finishes the
      // job. Never block the exit on a command that cannot be accepted.
      debugPrint('Azurose shutdown request failed: $error');
    }
  }

  Future<void> _quitApplication() async {
    if (_exitSent) {
      return;
    }
    _exitSent = true;
    // Let the frame the `engineStopped` state change scheduled finish rasterising, then give the
    // raster thread a moment to go idle. Destroying the GTK view while it was still drawing
    // crashed inside libgallium (I12); this wait is the verified mitigation. The frame wait is
    // bounded so a wedged renderer cannot keep the process alive.
    await WidgetsBinding.instance.endOfFrame.timeout(
      const Duration(milliseconds: 500),
      onTimeout: () {},
    );
    await Future<void>.delayed(_rasterSettle);
    // The Linux embedder implements SystemNavigator.pop by quitting the GTK application cleanly
    // (fl_platform_handler's system_navigator_pop -> quit_application), unlike exit(0), which
    // would skip the engine's and GTK's teardown.
    await SystemNavigator.pop();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
