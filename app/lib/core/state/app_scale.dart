/// The live UI scale (`ui.appScale` in settings `extra`, GAP-U1): lets users
/// scale the entire interface between 80% and 125% in 5% steps without breaking
/// the responsive layout (Desktop & Mobile).
library;

import 'dart:async';
import 'dart:convert';

import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The UI-state key for the interface scale factor (GAP-U1).
const String appScaleUiKey = 'ui.appScale';

/// Allowed scale bounds and discrete step (80% – 125%, 5% increments).
const double defaultAppScale = 1.0;
const double minAppScale = 0.80;
const double maxAppScale = 1.25;
const double appScaleStep = 0.05;
const int appScaleDivisions = 9;

/// Clamps [value] into `[minAppScale, maxAppScale]` and snaps to 5% steps.
double normalizeAppScale(double value) {
  if (!value.isFinite) {
    return defaultAppScale;
  }
  final double clamped = value.clamp(minAppScale, maxAppScale).toDouble();
  final int percent = ((clamped * 100) / 5).round() * 5;
  return (percent / 100.0).clamp(minAppScale, maxAppScale).toDouble();
}

/// Persisted interface scale factor, synced with `ui.appScale`.
final class AppScaleController extends Notifier<double> {
  bool _disposed = false;
  int? _handledSettingsGeneration;
  int _writeGeneration = 0;
  double _confirmed = defaultAppScale;
  int _confirmedGeneration = 0;

  @override
  double build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<ProjectionState>(projectionProvider, _onProjection);
    scheduleMicrotask(() {
      if (!_disposed) {
        _onProjection(null, ref.read(projectionProvider));
      }
    });
    unawaited(_load());
    return defaultAppScale;
  }

  void _onProjection(ProjectionState? previous, ProjectionState next) {
    final int? generation = next.snapshot?.settingsGeneration;
    if (generation == null || generation == _handledSettingsGeneration) {
      return;
    }
    final bool firstSnapshot = _handledSettingsGeneration == null;
    _handledSettingsGeneration = generation;
    if (firstSnapshot) {
      return;
    }
    unawaited(_load());
  }

  /// Persists [scale] (normalized to 5% steps in `[0.80, 1.25]`); setting `1.0`
  /// deletes the key so defaults stay clean. Rolls back on failure.
  Future<bool> setScale(double scale) async {
    final double normalized = normalizeAppScale(scale);
    final int writeGen = ++_writeGeneration;
    state = normalized;
    try {
      final bool isDefault = (normalized - defaultAppScale).abs() < 0.001;
      await ref.read(bridgeProvider).setUiState(<String, String?>{
        appScaleUiKey: isDefault ? null : jsonEncode(normalized),
      });
      if (!_disposed && writeGen >= _confirmedGeneration) {
        _confirmed = normalized;
        _confirmedGeneration = writeGen;
      }
      return true;
    } on Object catch (error) {
      debugPrint('AppScaleController.setScale failed: $error');
      if (!_disposed && writeGen == _writeGeneration) {
        state = _confirmed;
      }
      return false;
    }
  }

  /// Resets the scale back to 100%.
  Future<bool> reset() => setScale(defaultAppScale);

  Future<void> _load() async {
    final int generation = _writeGeneration;
    try {
      final Map<String, String> stored = await ref
          .read(bridgeProvider)
          .uiState();
      if (_disposed || generation != _writeGeneration) {
        return;
      }
      final double parsed = _decode(stored[appScaleUiKey]) ?? defaultAppScale;
      _confirmed = parsed;
      _confirmedGeneration = generation;
      if ((parsed - state).abs() > 0.0001) {
        state = parsed;
      }
    } on Object catch (error) {
      debugPrint('AppScaleController: UI state failed: $error');
    }
  }

  double? _decode(String? json) {
    if (json == null) {
      return null;
    }
    try {
      final Object? decoded = jsonDecode(json);
      if (decoded is num) {
        return normalizeAppScale(decoded.toDouble());
      }
      return null;
    } on FormatException {
      return null;
    }
  }
}

/// The live interface scale factor (`0.80` – `1.25`, default `1.0`).
final appScaleProvider = NotifierProvider<AppScaleController, double>(
  AppScaleController.new,
  name: 'appScale',
);
