/// Whether the title bar's window buttons show (`ShowTitlebar`, §4.1),
/// shared by the shell and the `/player` route's injected title bar
/// (WP5.3 review round 2 nit: the route showed the buttons even with
/// the setting off).
///
/// Extracted from `AppShell`'s local state so both title bars read one
/// value. Seeded from the bridge's shell settings, re-read on every
/// settings save (the generation guard mirrors the shell's).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Owns the `ShowTitlebar` value.
final class TitleBarWindowButtonsController extends Notifier<bool> {
  int? _handledGeneration;

  @override
  bool build() {
    _handledGeneration = ref
        .read(projectionProvider)
        .snapshot
        ?.settingsGeneration;
    ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      final int? generation = next.snapshot?.settingsGeneration;
      if (generation == null) {
        return;
      }
      if (_handledGeneration == null) {
        _handledGeneration = generation;
      } else if (generation != _handledGeneration) {
        _handledGeneration = generation;
        unawaited(reload());
      }
    });
    unawaited(reload());
    return true;
  }

  /// Re-reads the setting from the bridge.
  Future<void> reload() async {
    try {
      final ShellSettings shell = await ref
          .read(bridgeProvider)
          .shellSettings();
      if (!ref.mounted) {
        return;
      }
      state = shell.showTitlebar;
    } on Object catch (error) {
      debugPrint('TitleBarWindowButtons: reload failed: $error');
    }
  }
}

/// Whether window buttons show in the title bar (`ShowTitlebar`).
final NotifierProvider<TitleBarWindowButtonsController, bool>
titleBarWindowButtonsProvider =
    NotifierProvider<TitleBarWindowButtonsController, bool>(
      TitleBarWindowButtonsController.new,
      name: 'titleBarWindowButtons',
    );
