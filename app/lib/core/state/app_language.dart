/// The live UI language (WP5.17, D-24(10)): System by default, or an explicit
/// English / Vietnamese choice.
///
/// The choice is UI state (`ui.locale` in the settings `extra` map, GAP-U1),
/// never a Settings field, so a backup never carries it and a surface can
/// change it without a whole-struct save. The controller reads it once at
/// startup and again on every `Settings::Saved` (the settings generation
/// bump), and writes it optimistically so the switch is instant.
library;

import 'dart:async';
import 'dart:convert';

import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The UI-state key of the language choice (GAP-U1, WP5.17).
const String languageUiKey = 'ui.locale';

/// The languages Settings offers. [storedCode] is the `ui.locale` value; null
/// (key absent) is System, so the app follows the platform locale.
enum AppLanguage {
  system(null),
  english('en'),
  vietnamese('vi');

  const AppLanguage(this.storedCode);

  /// The persisted `ui.locale` language code, or null for System.
  final String? storedCode;

  /// The locale handed to `MaterialApp.router`; null follows the system.
  Locale? get locale => storedCode == null ? null : Locale(storedCode!);

  /// The language for a stored `ui.locale` code: an unknown or unreadable
  /// value falls back to System rather than to a half-translated UI.
  static AppLanguage fromStoredCode(String? code) => switch (code) {
    'en' => AppLanguage.english,
    'vi' => AppLanguage.vietnamese,
    _ => AppLanguage.system,
  };
}

/// The saved language, refreshed on every settings save.
///
/// Separate from the settings feature's controller: the composition root reads
/// this one enum for `MaterialApp.locale`, and watching the whole settings
/// controller here would force its load (and stale copy) at app start.
final class AppLanguageController extends Notifier<AppLanguage> {
  bool _disposed = false;

  /// The settings generation last re-read; null until the first snapshot. The
  /// value is read from `uiState` directly, so the startup read does not wait
  /// for a snapshot.
  int? _handledSettingsGeneration;

  /// Bumped on every local choice, so a `uiState` read that started before the
  /// write cannot land afterwards and revert the switch.
  int _writeGeneration = 0;

  /// Last language confirmed from disk (loaded or persisted) and its write
  /// generation, so an out-of-order failure rolls back to the persisted value
  /// without clobbering a newer write.
  AppLanguage _confirmed = AppLanguage.system;
  int _confirmedGeneration = 0;

  @override
  AppLanguage build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<ProjectionState>(projectionProvider, _onProjection);
    scheduleMicrotask(() {
      if (!_disposed) {
        _onProjection(null, ref.read(projectionProvider));
      }
    });
    unawaited(_load());
    return AppLanguage.system;
  }

  void _onProjection(ProjectionState? previous, ProjectionState next) {
    final int? generation = next.snapshot?.settingsGeneration;
    if (generation == null || generation == _handledSettingsGeneration) {
      return;
    }
    final bool firstSnapshot = _handledSettingsGeneration == null;
    _handledSettingsGeneration = generation;
    // `build()` already started the initial `uiState()` read; only re-read on
    // subsequent `Settings::Saved` bumps.
    if (firstSnapshot) {
      return;
    }
    unawaited(_load());
  }

  /// Stores [language]; null-equivalent [AppLanguage.system] deletes the key so
  /// the platform locale applies again. On failure the last confirmed choice
  /// stays (unless a newer write superseded this one) and false is returned for
  /// the surface's Retry snackbar.
  Future<bool> select(AppLanguage language) async {
    final int writeGen = ++_writeGeneration;
    state = language;
    try {
      final String? code = language.storedCode;
      await ref.read(bridgeProvider).setUiState(<String, String?>{
        languageUiKey: code == null ? null : jsonEncode(code),
      });
      if (!_disposed && writeGen >= _confirmedGeneration) {
        _confirmed = language;
        _confirmedGeneration = writeGen;
      }
      return true;
    } on Object catch (error) {
      debugPrint('AppLanguageController.select failed: $error');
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
      final AppLanguage language = AppLanguage.fromStoredCode(
        _decode(stored[languageUiKey]),
      );
      _confirmed = language;
      _confirmedGeneration = generation;
      if (language != state) {
        state = language;
      }
    } on Object catch (error) {
      // A failed read keeps System; the next save retries.
      debugPrint('AppLanguageController: UI state failed: $error');
    }
  }

  /// The language code inside a stored JSON text, or null when absent or not a string.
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

/// The live UI language (see the file doc).
final appLanguageProvider =
    NotifierProvider<AppLanguageController, AppLanguage>(
      AppLanguageController.new,
      name: 'appLanguage',
    );
