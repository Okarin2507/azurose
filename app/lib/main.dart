/// Bootstrap only (§3.8 `main.dart`): init the bridge, read the theme inputs, build the app.
///
/// The Linux runner passes its arguments here (`main(List<String> args)`): the paths and
/// `file://` URIs the app was launched with become the engine's cold-open URIs. A second launch
/// never reaches this function; the Rust `azurose_preinit` forwards it and exits (WP4.3).
library;

import 'dart:io';

import 'package:azurose/app/app.dart';
import 'package:azurose/app/shot/shot_host.dart';
import 'package:azurose/app/shot/shot_path.dart';
import 'package:azurose/app/shot/shot_plan.dart';
import 'package:azurose/app/system_ui.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/bridge/frb/frb_bridge.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  // WP6.5: edge-to-edge on Android (transparent bars, icons follow the theme).
  await configureAndroidSystemUi();
  // WP4.5: read the shot mode once. Unset means the whole harness is absent from the tree; a typo
  // in the step list exits before the bridge starts instead of capturing the wrong screens.
  final ShotPlan? shotPlan = _readShotPlan();
  // §7.3 rule 3: cap the decoded-image cache; covers are thumbnails (48 MB desktop, 32 MB mobile).
  final ImageCache imageCache = PaintingBinding.instance.imageCache;
  if (Platform.isAndroid || Platform.isIOS) {
    imageCache.maximumSizeBytes = 32 << 20;
    imageCache.maximumSize = 256;
  } else {
    imageCache.maximumSizeBytes = 48 << 20;
  }

  // WP6.5/WP9.7: on Android the platform plugin starts the Media3 service / engine and
  // adopts this exact engine instance from Dart; on iOS the Swift plugin registers the
  // AVAudioEngine backend and starts the statically linked Rust engine the same way. A
  // missing plugin (Linux or a test host) is a soft no-op; the bridge below still opens
  // its own engine.
  if (Platform.isAndroid) {
    await AndroidPlatform.ensureEngine();
  } else if (Platform.isIOS) {
    await IosPlatform.ensureEngine();
  }

  final Bridge bridge = FrbBridge();
  try {
    final BridgeInfo bridgeInfo = await bridge.init(
      silentBackend: _readSilentBackend(),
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
        overrides: [
          bridgeProvider.overrideWithValue(bridge),
          bridgeInfoProvider.overrideWithValue(bridgeInfo),
        ],
        child: shotPlan == null
            ? AzuroseApp(themeSetup: themeSetup)
            : ShotHost(plan: shotPlan, themeSetup: themeSetup),
      ),
    );
  } on Object catch (error, stackTrace) {
    if (shotPlan != null) {
      // A shot run must fail visibly: StartupFailureApp would stay up forever and no PNG would
      // be written, so the harness would hang until the CI timeout.
      stderr.writeln('Azurose shot: bootstrap failed: $error\n$stackTrace');
      exit(1);
    }
    // Never die without a window: show the failure screen instead. Engine-side panics have
    // already been written to native-error.log by the bridge's panic hook.
    debugPrint('Azurose bootstrap failed: $error\n$stackTrace');
    runApp(StartupFailureApp(details: error.toString()));
  }
}

/// Reads `AZUROSE_SHOT` / `AZUROSE_SHOT_STEPS` once; null when the mode is off.
ShotPlan? _readShotPlan() {
  final ShotPlan? plan;
  try {
    plan = ShotPlan.fromEnvironment(Platform.environment);
  } on FormatException catch (error) {
    stderr.writeln(
      'Azurose: invalid ${ShotPlan.stepsVariable}: ${error.message}',
    );
    exit(2);
  }
  if (plan != null) {
    _requireShotAppDir();
  }
  return plan;
}

/// Shot mode never touches the owner's real library (house rule 5).
void _requireShotAppDir() {
  final String? raw = Platform.environment['AZUROSE_APPDIR'];
  if (raw == null || raw.trim().isEmpty) {
    stderr.writeln(
      'Azurose: AZUROSE_SHOT needs AZUROSE_APPDIR set to a scratch directory.',
    );
    exit(2);
  }
  final String home = Platform.environment['HOME'] ?? '';
  if (home.isEmpty) {
    stderr.writeln(
      'Azurose: AZUROSE_SHOT needs HOME to validate AZUROSE_APPDIR.',
    );
    exit(2);
  }
  final String appDir;
  final String realDir;
  try {
    appDir = resolveShotPath(raw);
    realDir = resolveShotPath('$home/.azurose');
  } on Object catch (error) {
    stderr.writeln(
      'Azurose: AZUROSE_SHOT could not resolve AZUROSE_APPDIR safely: $error',
    );
    exit(2);
  }
  if (appDir == '/' ||
      appDir == realDir ||
      appDir.startsWith('$realDir/') ||
      realDir.startsWith('$appDir/')) {
    stderr.writeln(
      'Azurose: AZUROSE_APPDIR points at ~/.azurose; choose a scratch directory.',
    );
    exit(2);
  }
}

/// `AZUROSE_SILENT_BACKEND=1` runs the engine's no-audio backend and the null platform, which is
/// what scripted/headless captures use (no MPRIS, tray or speaker output on the owner's session).
bool _readSilentBackend() =>
    Platform.environment['AZUROSE_SILENT_BACKEND'] == '1';
