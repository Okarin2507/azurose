/// Feature flags shared by the shell and features (WP6.5 shell slot wiring, WP10.2c).
///
/// `ytmEnabledProvider` is the single switch the compact bar checks for slot 4
/// (YT Music replacing Stats, D-30), the desktop rail checks for its YT Music
/// item, and the Library compact header checks for its Stats action button.
///
/// A destination exists only when the engine was compiled with YouTube Music
/// (`projection.ytmCompiled`) **and** the user opted in (`settings.ytmEnabled`,
/// default `false` per D-31). The setting is read from the bridge like the
/// other shell switches (`TitleBarWindowButtonsController` /
/// `EnableAnimationsController`) and refreshed on every `Settings::Saved`
/// generation bump. Tests may still override `ytmEnabledProvider` directly.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Owns the persisted `YtmEnabled` value, re-read on every settings save.
final class YtmEnabledSettingController extends Notifier<bool> {
  bool _disposed = false;
  int? _handledSettingsGeneration;

  @override
  bool build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<ProjectionState>(projectionProvider, _onProjection);
    scheduleMicrotask(() {
      if (!_disposed) {
        _onProjection(null, ref.read(projectionProvider));
      }
    });
    return false;
  }

  void _onProjection(ProjectionState? previous, ProjectionState next) {
    final AppSnapshot? snapshot = next.snapshot;
    if (snapshot == null) {
      return;
    }
    final int generation = snapshot.settingsGeneration;
    if (generation == _handledSettingsGeneration) {
      return;
    }
    _handledSettingsGeneration = generation;
    unawaited(_refresh());
  }

  Future<void> _refresh() async {
    try {
      final AppSettings settings = await ref.read(bridgeProvider).settings();
      if (!_disposed && settings.ytmEnabled != state) {
        state = settings.ytmEnabled;
      }
    } on Object catch (error) {
      debugPrint('YtmEnabledSettingController: settings failed: $error');
    }
  }
}

/// The persisted `YtmEnabled` setting (default false until the first read).
final NotifierProvider<YtmEnabledSettingController, bool>
ytmSettingEnabledProvider = NotifierProvider<YtmEnabledSettingController, bool>(
  YtmEnabledSettingController.new,
  name: 'ytmSettingEnabled',
);

/// Whether the YouTube Music destination is active on this host.
///
/// `projection.ytmCompiled && settings.ytmEnabled`; a test can override this
/// provider with a constant value (the existing compact-slot tests do).
final Provider<bool> ytmEnabledProvider = Provider<bool>((Ref ref) {
  final bool compiled = ref.watch(
    projectionProvider.select((ProjectionState state) => state.ytmCompiled),
  );
  if (!compiled) {
    return false;
  }
  return ref.watch(ytmSettingEnabledProvider);
}, name: 'ytmEnabled');
