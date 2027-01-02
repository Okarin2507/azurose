/// Persisted visibility and one-time cinema-mode hint for the desktop full-player
/// music-video side panel (`AppSettings.ytmVideoPanelHidden` / `ytmVideoPanelHintShown`).
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Visibility and hint state for the music-video Lyrics & Queue panel.
@immutable
final class YtmVideoPanelState {
  const YtmVideoPanelState({
    required this.hidden,
    required this.hintShown,
    required this.loaded,
  });

  static const YtmVideoPanelState initial = YtmVideoPanelState(
    hidden: false,
    hintShown: true,
    loaded: false,
  );

  final bool hidden;
  final bool hintShown;
  final bool loaded;

  YtmVideoPanelState copyWith({bool? hidden, bool? hintShown, bool? loaded}) =>
      YtmVideoPanelState(
        hidden: hidden ?? this.hidden,
        hintShown: hintShown ?? this.hintShown,
        loaded: loaded ?? this.loaded,
      );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is YtmVideoPanelState &&
          other.hidden == hidden &&
          other.hintShown == hintShown &&
          other.loaded == loaded;

  @override
  int get hashCode => Object.hash(hidden, hintShown, loaded);
}

/// Manages the music-video Cinema mode (hiding/showing Lyrics & Queue) and its
/// one-time keyboard/double-click hint, synced with `AppSettings`.
final class YtmVideoPanelController extends Notifier<YtmVideoPanelState> {
  bool _disposed = false;
  int _writeGen = 0;

  @override
  YtmVideoPanelState build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<int>(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.settingsGeneration ?? 0,
      ),
      (int? previous, int next) {
        if (previous != null && next != previous) {
          unawaited(_load());
        }
      },
    );
    scheduleMicrotask(() {
      if (!_disposed) {
        unawaited(_load());
      }
    });
    return YtmVideoPanelState.initial;
  }

  Future<void> _load() async {
    final int gen = _writeGen;
    try {
      final AppSettings settings = await ref.read(bridgeProvider).settings();
      if (_disposed || gen != _writeGen) {
        return;
      }
      state = YtmVideoPanelState(
        hidden: settings.ytmVideoPanelHidden,
        hintShown: settings.ytmVideoPanelHintShown,
        loaded: true,
      );
    } on Object catch (error) {
      debugPrint('YtmVideoPanelController.load failed: $error');
    }
  }

  /// Toggles the Lyrics & Queue side panel in Video mode (`T` or video double-click).
  Future<void> togglePanel() async {
    final bool nextHidden = !state.hidden;
    final int gen = ++_writeGen;
    state = state.copyWith(hidden: nextHidden, loaded: true);
    await _persist(
      gen,
      (AppSettings s) => s.copyWith(ytmVideoPanelHidden: nextHidden),
    );
  }

  /// Shows the one-time Cinema mode tip when entering Video mode with the panel visible.
  Future<void> maybeShowHint(String message) async {
    if (!state.loaded || state.hintShown || state.hidden) {
      return;
    }
    final int gen = ++_writeGen;
    state = state.copyWith(hintShown: true);
    ref.read(actionSnackBarProvider).show(SnackMessage(text: message));
    await _persist(
      gen,
      (AppSettings s) => s.copyWith(ytmVideoPanelHintShown: true),
    );
  }

  Future<void> _persist(
    int gen,
    AppSettings Function(AppSettings current) update,
  ) async {
    try {
      final Bridge bridge = ref.read(bridgeProvider);
      final AppSettings current = await bridge.settings();
      if (_disposed || gen != _writeGen) {
        return;
      }
      await bridge.saveSettings(update(current));
    } on Object catch (error) {
      debugPrint('YtmVideoPanelController.persist failed: $error');
    }
  }
}

/// Persisted state and toggle for the music-video Lyrics & Queue panel.
final NotifierProvider<YtmVideoPanelController, YtmVideoPanelState>
ytmVideoPanelProvider =
    NotifierProvider<YtmVideoPanelController, YtmVideoPanelState>(
      YtmVideoPanelController.new,
      name: 'ytmVideoPanel',
    );
