/// Clean exit (WP4.2 B1/I1) and desktop window requests (WP5.8): window close,
/// `WindowCommand` (Quit / Raise / Toggle / ToggleMiniPlayer) and `ShutdownComplete`.
///
/// The Linux embedder turns the window's close button into `System.requestAppExit`; Flutter asks
/// `AppLifecycleListener.onExitRequested`, and this widget keeps the window up while the engine
/// flushes — unless the close means "hide to the tray" (settings + tray availability, see
/// `close_to_tray.dart`), which cancels the exit and hides the runner window instead. A
/// SIGTERM / SIGINT arrives instead as `WindowCommand(Quit)` followed by `ShutdownComplete`
/// from the engine's signal handler.
///
/// Both paths must wait for `ShutdownComplete`, never exit on the quit request alone: the
/// coordinator writes the session, listens and settings just before it emits that event. Exiting
/// earlier loses them and, because the single-instance lock lives until the process ends, leaves
/// the next launch thinking an instance is still running.
library;

import 'dart:async';
import 'dart:ui' show AppExitResponse;

import 'package:azurose/app/close_to_tray.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/capabilities.dart';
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

  /// The one close request in flight (review r1): a second close (window button while
  /// the first-close prompt is open) joins this future instead of stacking a second
  /// prompt or running the decision twice.
  Future<AppExitResponse>? _closeFuture;

  bool get _closeInFlight => _closeFuture != null;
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
  ///
  /// Close-to-tray (WP5.8) intercepts the close when the setting and a live tray say so:
  /// hide the window and cancel the exit, engine untouched. Anything else keeps the
  /// flush-then-exit contract (B1): the engine writes its files before `ShutdownComplete`,
  /// and only then may the embedder quit.
  Future<AppExitResponse> _onExitRequested() =>
      _closeFuture ??= _runCloseRequest();

  Future<void> _exitMiniModeIfActive({bool awaitPersist = false}) async {
    if (awaitPersist || ref.read(miniPlayerModeProvider)) {
      await ref
          .read(miniPlayerModeProvider.notifier)
          .exit(awaitPersist: awaitPersist);
    }
  }

  Future<AppExitResponse> _runCloseRequest() async {
    try {
      final Bridge bridge = ref.read(bridgeProvider);
      AppSettings? settings;
      try {
        settings = await bridge.settings();
      } on Object catch (error) {
        debugPrint('Azurose close: settings unreadable, quitting: $error');
      }
      final bool trayAvailable =
          ref.read(projectionProvider).snapshot?.platform.trayAvailable ??
          false;
      final CloseAction action = resolveCloseAction(
        minimizeToTray: settings?.minimizeToTray,
        trayAvailable: trayAvailable,
      );
      if (action == CloseAction.hideToTray) {
        await _exitMiniModeIfActive();
        await ref.read(windowControlsProvider).hide();
        return AppExitResponse.cancel;
      }
      if (action == CloseAction.ask && settings != null) {
        await _exitMiniModeIfActive();
        final CloseChoice? choice = await _promptUnlessStopped();
        // Dismissed (Esc / barrier), or the engine stopped under the prompt (SIGTERM
        // quit racing the close): stay open on dismissal, exit when the flush happened.
        if (choice == null && !ref.read(projectionProvider).engineStopped) {
          return AppExitResponse.cancel;
        }
        if (choice != null) {
          if (choice.remember) {
            await _rememberCloseChoice(bridge, choice.minimize);
          }
          if (choice.minimize && !ref.read(projectionProvider).engineStopped) {
            await ref.read(windowControlsProvider).hide();
            return AppExitResponse.cancel;
          }
        }
      }
      await _exitMiniModeIfActive(awaitPersist: true);
      await _stopEngineAndWait();
      // The engine has stopped (or the timeout expired): allow the embedder to quit.
      return AppExitResponse.exit;
    } finally {
      _closeFuture = null;
    }
  }

  /// Shows the first-close prompt, but loses the race gracefully when the engine stops
  /// underneath it (review r1: tray Exit / SIGTERM while the prompt is open): the dialog
  /// is dismissed and null returns, which the caller reads via `engineStopped` as exit.
  Future<CloseChoice?> _promptUnlessStopped() async {
    bool promptCompleted = false;
    final Future<CloseChoice?> prompt = showClosePrompt().then((
      CloseChoice? choice,
    ) {
      promptCompleted = true;
      return choice;
    });
    final CloseChoice? choice = await Future.any<CloseChoice?>(
      <Future<CloseChoice?>>[
        prompt,
        _engineStopped.future.then<CloseChoice?>((_) => null),
      ],
    );
    if (!promptCompleted && _engineStopped.isCompleted) {
      dismissClosePrompt();
    }
    return choice;
  }

  /// Persists the first-close answer so the next close never asks again (legacy parity).
  ///
  /// Re-reads the settings right before saving (review r1): the copy read before the
  /// prompt would revert changes made while it was open (e.g. the tray's Watch folders
  /// toggle). A failed save must not trap the window open: the choice still applies to
  /// this close.
  Future<void> _rememberCloseChoice(Bridge bridge, bool minimize) async {
    try {
      final AppSettings fresh = await bridge.settings();
      await bridge.saveSettings(fresh.copyWith(minimizeToTray: minimize));
    } on Object catch (error) {
      debugPrint('Azurose close: could not remember the choice: $error');
    }
  }

  /// `WindowCommand(Quit)`: SIGTERM/SIGINT, the tray or the media session asked to close.
  Future<void> _onQuitRequested() async {
    await _exitMiniModeIfActive(awaitPersist: true);
    await _stopEngineAndWait();
    if (!_closeInFlight) {
      // No window close is waiting to return its own `exit`; quit here instead.
      await _quitApplication();
    }
  }

  void _onProjection(ProjectionState? previous, ProjectionState next) {
    // WP5.8 window requests: every WindowCommand is an edge (windowActionSeq), so a
    // repeated Raise/Toggle from the tray, MPRIS or a second launch acts again. Quit
    // keeps its own bool path below and through _onQuitRequested.
    if (next.windowActionSeq != (previous?.windowActionSeq ?? 0)) {
      switch (next.windowAction) {
        case WindowAction.raise:
          unawaited(ref.read(windowControlsProvider).raise());
        case WindowAction.toggle:
          unawaited(ref.read(windowControlsProvider).toggleVisible());
        case WindowAction.toggleMiniPlayer:
          // WP5.20b (S12, D-30): tray/MPRIS switches the desktop mini player.
          // Non-desktop hosts have no mini-card mode, so keep the old raise.
          if (ref.read(capabilitiesProvider).supportsMiniPlayerWindow) {
            unawaited(ref.read(miniPlayerModeProvider.notifier).toggle());
          } else {
            unawaited(ref.read(windowControlsProvider).raise());
          }
        case WindowAction.quit || null:
          break;
      }
    }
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
