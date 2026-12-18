/// The borderless window's close request (shared by the title bar and the
/// desktop mini-player surface, WP5.20b).
///
/// It goes through the cancelable `System.requestAppExit` the embedder sends
/// for a window close (`handleRequestAppExit`), so the shutdown observer
/// answers cancel (hide to tray / prompt dismissed) or exit after the engine
/// flushed; only an `exit` answer asks the embedder to exit for real.
library;

import 'dart:async';
import 'dart:ui' show AppExitResponse, AppExitType;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

/// Requests a normal window close (close-to-tray / first-close prompt / clean
/// shutdown). Never throws: a failed close leaves the window open and logs.
Future<void> requestWindowClose() async {
  try {
    final AppExitResponse response = await WidgetsBinding.instance
        .handleRequestAppExit();
    if (response == AppExitResponse.exit) {
      await ServicesBinding.instance.exitApplication(AppExitType.required);
    }
  } on Object catch (error) {
    debugPrint('requestWindowClose failed: $error');
  }
}

/// Fire-and-forget variant for button handlers.
void closeWindow() => unawaited(requestWindowClose());
