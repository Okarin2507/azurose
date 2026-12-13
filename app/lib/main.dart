/// Bootstrap only (§3.8 `main.dart`): init the bridge, read the theme inputs, build the app.
///
/// The Linux runner passes its arguments here (`main(List<String> args)`): the paths and
/// `file://` URIs the app was launched with become the engine's cold-open URIs. A second launch
/// never reaches this function; the Rust `azurose_preinit` forwards it and exits (WP4.3).
library;

import 'dart:io';

import 'package:azurose/app/app.dart';
import 'package:azurose/app/shot/shot_host.dart';
import 'package:azurose/app/shot/shot_plan.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/bridge/frb_bridge.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  // WP4.5: read the shot mode once. Unset means the whole harness is absent from the tree; a typo
  // in the step list exits before the bridge starts instead of capturing the wrong screens.
  final ShotPlan? shotPlan = _readShotPlan();
  // §7.3 rule 3: cap the decoded-image cache; covers are thumbnails, 48 MB is the P4 budget.
  PaintingBinding.instance.imageCache.maximumSizeBytes = 48 << 20;

  final Bridge bridge = FrbBridge();
  try {
    await bridge.init(
      openUris: args
          .where((String arg) => arg.isNotEmpty && !arg.startsWith('-'))
          .toList(growable: false),
    );
    final ThemeSetup themeSetup = await bridge.themeSetup();
    runApp(
      ProviderScope(
        // §3.8 rule 8: Riverpod 3 retries failed providers by default. Engine commands are not
        // idempotent, so the whole app opts out and surfaces the error state instead.
        retry: (int retryCount, Object error) => null,
        overrides: [bridgeProvider.overrideWithValue(bridge)],
        child: shotPlan == null
            ? AzuroseApp(themeSetup: themeSetup)
            : ShotHost(plan: shotPlan, themeSetup: themeSetup),
      ),
    );
  } on Object catch (error, stackTrace) {
    // Never die without a window: show the failure screen instead. Engine-side panics have
    // already been written to native-error.log by the bridge's panic hook.
    debugPrint('Azurose bootstrap failed: $error\n$stackTrace');
    runApp(StartupFailureApp(details: error.toString()));
  }
}

/// Reads `AZUROSE_SHOT` / `AZUROSE_SHOT_STEPS` once; null when the mode is off.
ShotPlan? _readShotPlan() {
  try {
    return ShotPlan.fromEnvironment(Platform.environment);
  } on FormatException catch (error) {
    stderr.writeln(
      'Azurose: invalid ${ShotPlan.stepsVariable}: ${error.message}',
    );
    exit(2);
  }
}
