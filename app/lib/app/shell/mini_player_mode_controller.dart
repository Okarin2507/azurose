/// The desktop mini-player mode (S12, UX_SPEC §2.4 item 6, D-30 / WP5.20b).
///
/// One bool owned by the shell: true swaps the full shell chrome for
/// `DesktopMiniPlayerSurface` and asks the GTK runner to shrink the same
/// window into the compact always-on-top card. The mini card's last position
/// is UI state (`ui.mini_x` / `ui.mini_y`, JSON numbers, GAP-U1): read before
/// entering, written best-effort (non-blocking) after the runner returns it
/// on exit so a moving window never waits on storage.
library;

import 'dart:async';
import 'dart:convert';

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:azurose/features/player/player.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// The UI-state keys of the mini-player window position (UX_SPEC §6.6).
const String miniXUiKey = 'ui.mini_x';
const String miniYUiKey = 'ui.mini_y';

/// Default mini-card size (the runner clamps it to 340x128 .. 520x220).
const int miniWindowDefaultWidth = 380;
const int miniWindowDefaultHeight = 148;

/// Toggles the desktop mini-player mode and persists its window position.
final class MiniPlayerModeController extends Notifier<bool> {
  Future<void>? _inFlight;
  Future<void>? _persistFuture;
  bool _disposed = false;

  @override
  bool build() {
    ref.onDispose(() => _disposed = true);
    return false;
  }

  bool get _supported =>
      ref.read(capabilitiesProvider).supportsMiniPlayerWindow;

  bool _onOnboardingRoute(GoRouter router) {
    final String path = router.routerDelegate.currentConfiguration.uri.path;
    return path == OnboardingRoutes.onboarding;
  }

  bool _isNonShellTopRoute(GoRouter router) {
    final matches = router.routerDelegate.currentConfiguration.matches;
    if (matches.isEmpty) {
      return false;
    }
    final String top = matches.last.matchedLocation;
    return top == PlayerRoutes.fullPlayer || top.startsWith('/stats/recap/');
  }

  /// Ctrl+M / tray `ToggleMiniPlayer` / the overflow menu: enter or exit.
  Future<void> toggle() async {
    if (_inFlight != null || _disposed || !_supported) {
      return;
    }
    if (state) {
      await exit();
    } else {
      await enter();
    }
  }

  /// Enters mini mode at the remembered position, if any.
  Future<void> enter() async {
    if (_inFlight != null || _disposed || state || !_supported) {
      return;
    }
    if (appNavigatorKey.currentContext != null) {
      final GoRouter router = ref.read(routerProvider);
      if (_onOnboardingRoute(router)) {
        return;
      }
      while (router.canPop() && _isNonShellTopRoute(router)) {
        router.pop();
      }
    }
    final Future<void> run = _doEnter();
    _inFlight = run;
    try {
      await run;
    } finally {
      if (identical(_inFlight, run)) {
        _inFlight = null;
      }
    }
  }

  Future<void> _doEnter() async {
    final Bridge bridge = ref.read(bridgeProvider);
    int? x;
    int? y;
    try {
      final Map<String, String> stored = await bridge.uiState();
      x = _decodeInt(stored[miniXUiKey]);
      y = _decodeInt(stored[miniYUiKey]);
    } on Object catch (error) {
      debugPrint('MiniPlayerModeController: uiState read failed: $error');
    }
    if (_disposed) {
      return;
    }
    if (x == null || y == null) {
      x = null;
      y = null;
    }
    final bool entered = await ref
        .read(windowControlsProvider)
        .enterMiniMode(x: x, y: y);
    if (!entered || _disposed) {
      return;
    }
    state = true;
  }

  /// Restores the main window and remembers where the mini card was left.
  ///
  /// Pass [awaitPersist] during app shutdown so any in-flight transition and
  /// `ui.mini_x`/`ui.mini_y` write finish before the engine stops.
  Future<void> exit({bool awaitPersist = false}) async {
    if (_disposed) {
      return;
    }
    final Future<void>? pending = _inFlight;
    if (pending != null) {
      if (!awaitPersist) {
        return;
      }
      await pending;
      if (_disposed) {
        return;
      }
    }
    if (state) {
      final Future<void> run = _doExit();
      _inFlight = run;
      try {
        await run;
      } finally {
        if (identical(_inFlight, run)) {
          _inFlight = null;
        }
      }
    }
    if (awaitPersist && _persistFuture != null) {
      await _persistFuture;
    }
  }

  Future<void> _doExit() async {
    final WindowControls controls = ref.read(windowControlsProvider);
    final Bridge bridge = ref.read(bridgeProvider);
    final ({int x, int y})? position = await controls.exitMiniMode();
    if (_disposed) {
      return;
    }
    state = false;
    if (position != null) {
      final Future<void> save = _persistPosition(bridge, position);
      _persistFuture = save;
      unawaited(
        save.whenComplete(() {
          if (identical(_persistFuture, save)) {
            _persistFuture = null;
          }
        }),
      );
    }
  }

  Future<void> _persistPosition(
    Bridge bridge,
    ({int x, int y}) position,
  ) async {
    try {
      await bridge.setUiState(<String, String?>{
        miniXUiKey: jsonEncode(position.x),
        miniYUiKey: jsonEncode(position.y),
      });
    } on Object catch (error) {
      if (!_disposed) {
        debugPrint('MiniPlayerModeController: saving position failed: $error');
      }
    }
  }

  /// One UI-state value as an integer, or null when absent/unreadable.
  int? _decodeInt(String? stored) {
    if (stored == null) {
      return null;
    }
    try {
      final Object? decoded = jsonDecode(stored);
      if (decoded is int) {
        return decoded;
      }
      if (decoded is num) {
        return decoded.round();
      }
      return null;
    } on FormatException {
      return null;
    }
  }
}

/// Whether the desktop mini-player surface is showing.
final NotifierProvider<MiniPlayerModeController, bool> miniPlayerModeProvider =
    NotifierProvider<MiniPlayerModeController, bool>(
      MiniPlayerModeController.new,
      name: 'miniPlayerMode',
    );
