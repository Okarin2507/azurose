/// Android edge-to-edge system UI (WP6.5).
///
/// The window draws behind transparent status and navigation bars; the app's own
/// surfaces extend underneath and every shell surface applies `SafeArea` for the
/// insets. Icon brightness follows the active light/dark theme through an
/// `AnnotatedRegion` in `app.dart`, while this bootstrap call selects the
/// edge-to-edge mode itself (Flutter's default on current targets, stated
/// explicitly so older API levels match).
library;

import 'dart:io' show Platform;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' show Colors;

const Color _transparent = Colors.transparent;

/// The transparent overlay style for [brightness]; dark surfaces get light icons.
SystemUiOverlayStyle systemUiOverlayStyleFor(Brightness brightness) {
  final bool dark = brightness == Brightness.dark;
  return SystemUiOverlayStyle(
    statusBarColor: _transparent,
    systemNavigationBarColor: _transparent,
    systemNavigationBarDividerColor: _transparent,
    statusBarIconBrightness: dark ? Brightness.light : Brightness.dark,
    statusBarBrightness: brightness,
    systemNavigationBarIconBrightness: dark ? Brightness.light : Brightness.dark,
    systemStatusBarContrastEnforced: false,
    systemNavigationBarContrastEnforced: false,
  );
}

/// Switches Android to edge-to-edge. A no-op on every other host; [force] lets
/// tests exercise the platform channel on the Linux test VM.
Future<void> configureAndroidSystemUi({bool force = false}) async {
  if (!force && !Platform.isAndroid) {
    return;
  }
  await SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  SystemChrome.setSystemUIOverlayStyle(
    systemUiOverlayStyleFor(Brightness.light),
  );
}
