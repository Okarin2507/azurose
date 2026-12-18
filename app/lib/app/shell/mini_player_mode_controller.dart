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

import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The UI-state keys of the mini-player window position (UX_SPEC §6.6).
const String miniXUiKey = 'ui.mini_x';
const String miniYUiKey = 'ui.mini_y';

/// Default mini-card size (the runner clamps it to 340x128 .. 520x220).
const int miniWindowDefaultWidth = 380;
const int miniWindowDefaultHeight = 148;

/// Toggles the desktop mini-player mode and persists its window position.
final class MiniPlayerModeController extends Notifier<bool> {
  bool _busy = false;
  bool _disposed = false;

  @override
  bool build() {
    ref.onDispose(() => _disposed = true);
    return false;
  }

  bool get _isDesktop => ref.read(capabilitiesProvider).isDesktop;

  /// Ctrl+M / tray `ToggleMiniPlayer` / the overflow menu: enter or exit.
  Future<void> toggle() async {
    if (_busy || _disposed || !_isDesktop) {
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
    if (_busy || _disposed || state || !_isDesktop) {
      return;
    }
    _busy = true;
    try {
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
      await ref.read(windowControlsProvider).enterMiniMode(x: x, y: y);
      if (_disposed) {
        return;
      }
      state = true;
    } finally {
      _busy = false;
    }
  }

  /// Restores the main window and remembers where the mini card was left.
  Future<void> exit() async {
    if (_busy || _disposed || !state) {
      return;
    }
    _busy = true;
    try {
      final WindowControls controls = ref.read(windowControlsProvider);
      final Bridge bridge = ref.read(bridgeProvider);
      final ({int x, int y})? position = await controls.exitMiniMode();
      if (_disposed) {
        return;
      }
      state = false;
      if (position != null) {
        unawaited(_persistPosition(bridge, position));
      }
    } finally {
      _busy = false;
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
