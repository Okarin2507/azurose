/// The app's Documents folder as an iOS library folder.
///
/// Files the user copies in through the Files app (On My iPhone → Azurose) or
/// picks in the app all land in Documents. The engine only scans configured
/// library folders and never watches them on iOS, so the folder has to be
/// registered explicitly, and a rescan is how new files are found.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/ios_platform.dart';

/// Registers the Documents folder as a library folder and scans the library.
///
/// Falls back to a plain rescan when the plugin is absent.
Future<void> scanIosDocuments(Bridge bridge) async {
  final String? documents = await IosPlatform.iosDocumentsPath();
  if (documents == null) {
    await bridge.rescanLibrary();
    return;
  }
  await bridge.scanFolders(<String>[documents]);
}

/// Rescans the library, registering the Documents folder on the first run.
Future<void> rescanIosLibrary(Bridge bridge) async {
  final String? documents = await IosPlatform.iosDocumentsPath();
  if (documents != null) {
    final AppSettings settings = await bridge.settings();
    if (!settings.libraryFolders.contains(documents)) {
      await bridge.scanFolders(<String>[documents]);
      return;
    }
  }
  await bridge.rescanLibrary();
}
