/// The Material UI accent colour source (`ui.accentSource` in settings `extra`,
/// GAP-U1): Default (Azurose orange), Cover (playing album art), or Wallpaper
/// (Android Material You / Linux wallpaper or XDG Portal accent; iOS falls back
/// to Default).
///
/// The controller returns `AccentSource?`: `null` means no explicit `ui.accentSource`
/// key is stored yet, so callers fall back to the legacy `settings.accentFromCover`
/// boolean (`true` -> [AccentSource.cover], `false` -> [AccentSource.defaultAccent])
/// for seamless upgrades and backward compatibility with existing tests.
library;

import 'dart:async';
import 'dart:convert';

import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The UI-state key for the accent colour source (GAP-U1).
const String accentSourceUiKey = 'ui.accentSource';

/// Where the Material 3 theme seed comes from.
enum AccentSource {
  defaultAccent('default'),
  cover('cover'),
  wallpaper('wallpaper');

  const AccentSource(this.storedCode);

  /// The persisted `ui.accentSource` string.
  final String storedCode;

  /// Parses a stored `ui.accentSource` code, or returns null when absent/unknown.
  static AccentSource? fromStoredCode(String? code) => switch (code) {
    'default' => AccentSource.defaultAccent,
    'cover' => AccentSource.cover,
    'wallpaper' => AccentSource.wallpaper,
    _ => null,
  };

  /// Resolves the effective source from an optional [override] and the legacy
  /// [accentFromCover] boolean.
  static AccentSource resolve({
    required AccentSource? override,
    required bool accentFromCover,
  }) =>
      override ??
      (accentFromCover ? AccentSource.cover : AccentSource.defaultAccent);
}

/// Persisted Material accent source, synced with `ui.accentSource`.
final class AccentSourceController extends Notifier<AccentSource?> {
  bool _disposed = false;
  int? _handledSettingsGeneration;
  int _writeGeneration = 0;
  AccentSource? _confirmed;
  int _confirmedGeneration = 0;

  @override
  AccentSource? build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<ProjectionState>(projectionProvider, _onProjection);
    scheduleMicrotask(() {
      if (!_disposed) {
        _onProjection(null, ref.read(projectionProvider));
      }
    });
    unawaited(_load());
    return null;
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

  /// Stores [source] optimistically in `ui.accentSource`; rolls back on error.
  Future<bool> select(AccentSource source) async {
    final int writeGen = ++_writeGeneration;
    state = source;
    try {
      await ref.read(bridgeProvider).setUiState(<String, String?>{
        accentSourceUiKey: jsonEncode(source.storedCode),
      });
      if (!_disposed && writeGen >= _confirmedGeneration) {
        _confirmed = source;
        _confirmedGeneration = writeGen;
      }
      return true;
    } on Object catch (error) {
      debugPrint('AccentSourceController.select failed: $error');
      if (!_disposed && writeGen == _writeGeneration) {
        state = _confirmed;
      }
      return false;
    }
  }

  Future<void> _load() async {
    final int generation = _writeGeneration;
    try {
      final Map<String, String> stored = await ref
          .read(bridgeProvider)
          .uiState();
      if (_disposed || generation != _writeGeneration) {
        return;
      }
      final AccentSource? parsed = AccentSource.fromStoredCode(
        _decode(stored[accentSourceUiKey]),
      );
      _confirmed = parsed;
      _confirmedGeneration = generation;
      if (parsed != state) {
        state = parsed;
      }
    } on Object catch (error) {
      debugPrint('AccentSourceController: UI state failed: $error');
    }
  }

  String? _decode(String? json) {
    if (json == null) {
      return null;
    }
    try {
      final Object? decoded = jsonDecode(json);
      return decoded is String ? decoded : null;
    } on FormatException {
      return null;
    }
  }
}

/// The live Material accent source override (null falls back to `accentFromCover`).
final accentSourceProvider =
    NotifierProvider<AccentSourceController, AccentSource?>(
      AccentSourceController.new,
      name: 'accentSource',
    );
