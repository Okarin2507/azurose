/// The app's typed facade over the iOS platform plugin (WP9.6/WP9.7).
///
/// Uses the same `dev.okarin.azurose/platform` method channel as the Android
/// plugin, with iOS-only methods for the document picker and the library
/// folders the user picked. Every call is soft on a missing
/// plugin (desktop, or a test without the channel): it returns `null` instead
/// of throwing `MissingPluginException`, matching the Android facade.
/// `ensureEngine()` is also soft on `PlatformException` (matching Android
/// bootstrap) so startup never aborts before `runApp`. Picker and root-query
/// methods propagate `PlatformException` so callers surface transient picker
/// failures and can offer Retry.
library;

import 'package:flutter/services.dart';

/// Channel shared with `packages/azurose_platform/ios` (WP9.4).
const String iosPlatformChannelName = 'dev.okarin.azurose/platform';

/// What a document is picked for; the Swift plugin maps it to the selectable file types.
enum IosDocumentKind { image, playlist, history, peq }

/// Small typed wrapper over the iOS platform channel.
abstract final class IosPlatform {
  static const MethodChannel channel = MethodChannel(iosPlatformChannelName);

  /// Starts the iOS audio backend/engine; null when the plugin is absent or
  /// returns a platform error so `main()` can still fall through to `FrbBridge`.
  static Future<bool?> ensureEngine() => _callSoft<bool>('ensureEngine');

  /// Opens the iOS document picker for music folders and returns them as library
  /// folders (`root:<rootId>`, ADR 0002); null when the plugin is absent, empty
  /// when cancelled.
  static Future<List<String>?> pickIosMusicFolders() =>
      _callList('pickIosMusicFolders');

  /// Gives up the app's access to a library [folder] the user removed.
  static Future<void> forgetIosMusicFolder(String folder) =>
      _call<void>('forgetIosMusicFolder', <String, Object>{'folder': folder});

  /// Opens the iOS audio file picker, copies the picked files into the app's
  /// Documents folder and returns their paths there; null when the plugin is
  /// absent, empty when cancelled.
  static Future<List<String>?> pickIosMusicFiles() =>
      _callList('pickIosMusicFiles');

  /// Opens the iOS document picker and returns temporary copies of the picked documents; null
  /// when the plugin is absent, empty when cancelled.
  static Future<List<String>?> pickIosDocuments(
    IosDocumentKind kind, {
    bool multiple = false,
  }) => _callList('pickIosDocuments', <String, Object>{
    'kind': kind.name,
    'multiple': multiple,
  });

  /// Opens the iOS folder picker for an export and returns the path to write (one entry); null
  /// when the plugin is absent, empty when cancelled.
  static Future<List<String>?> pickIosExportFile(String name) =>
      _callList('pickIosExportFile', <String, Object>{'name': name});

  /// Calls [callback] each time files shared from another app (Share → Azurose) were imported or
  /// refused; [takeIosSharedFiles] has the outcome. Null stops listening.
  static void onSharedFiles(VoidCallback? callback) =>
      channel.setMethodCallHandler(
        callback == null
            ? null
            : (MethodCall call) async {
                if (call.method == 'iosSharedFilesImported') {
                  callback();
                }
              },
      );

  /// The paths in the Documents folder of files shared from other apps since the last call; null
  /// when the plugin is absent, empty when there were none. Throws when none could be imported.
  static Future<List<String>?> takeIosSharedFiles() =>
      _callList('takeIosSharedFiles');

  /// Whether a pick failed only because another document picker is still on screen.
  static bool isPickerBusy(Object error) =>
      error is PlatformException && error.code == 'picker_busy';

  /// The native picker error code when [error] is a [PlatformException], or null otherwise.
  static String? pickerErrorCode(Object error) =>
      error is PlatformException && error.code.isNotEmpty ? error.code : null;

  /// The library folders iOS lets the app read now (`root:<rootId>`): the
  /// Documents folder and every picked folder that opened. Null when the plugin
  /// is absent.
  static Future<List<String>?> iosAccessibleRoots() =>
      _callList('iosAccessibleRoots');

  /// The `root:<rootId>` folders whose saved bookmark could not be opened on this launch; null
  /// when the plugin is absent.
  static Future<List<String>?> iosLostRoots() => _callList('iosLostRoots');

  /// Reads the iOS diagnostics log (`azurose-ios-log.txt`), which never contains file names or
  /// paths; null when the plugin is absent.
  static Future<String?> iosDiagnosticsLog() =>
      _callSoft<String>('iosDiagnosticsLog');

  static Future<T?> _callSoft<T>(String method) async {
    try {
      return await channel.invokeMethod<T>(method);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  static Future<T?> _call<T>(
    String method, [
    Map<String, Object>? arguments,
  ]) async {
    try {
      return await channel.invokeMethod<T>(method, arguments);
    } on MissingPluginException {
      return null;
    }
  }

  static Future<List<String>?> _callList(
    String method, [
    Map<String, Object>? arguments,
  ]) async {
    try {
      return await channel.invokeListMethod<String>(method, arguments);
    } on MissingPluginException {
      return null;
    }
  }
}
