/// The iOS library folders.
///
/// The library stores a folder as `root:<rootId>` (ADR 0002), because the real path changes with
/// every install. The Swift plugin hands the IDs out and the engine turns them into paths.
///
/// Files the user copies in through the Files app (On My iPhone → Azurose),
/// picks in the app or shares from another app all land in the app's own
/// Documents folder. The engine only scans configured library folders and
/// never watches them on iOS, so that folder has to be registered explicitly,
/// and a rescan is how new files are found.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/ios_platform.dart';

const String _rootPrefix = 'root:';

/// The app's Documents folder. The plugin opens it at every launch (`documentsRootId`).
const String iosDocumentsFolder = '${_rootPrefix}documents';

/// What the user sees for a library [folder]: the name of an iOS root, or the path on every other
/// platform.
String libraryFolderLabel(AppLocalizations l10n, String folder) {
  if (folder == iosDocumentsFolder) {
    return l10n.settingsIosDocumentsFolder;
  }
  return folder.startsWith(_rootPrefix)
      ? folder.substring(_rootPrefix.length)
      : folder;
}

/// Registers the Documents folder as a library folder and scans the library.
Future<void> scanIosDocuments(Bridge bridge) =>
    bridge.scanFolders(const <String>[iosDocumentsFolder]);

/// Rescans the library, registering the Documents folder on the first run.
Future<void> rescanIosLibrary(Bridge bridge) async {
  final AppSettings settings = await bridge.settings();
  await (settings.libraryFolders.contains(iosDocumentsFolder)
      ? bridge.rescanLibrary()
      : scanIosDocuments(bridge));
}

/// Responds to a Files-app change inside `Documents/`: registers and scans it when audio files are
/// present; when emptied, only rescans if `Documents/` was already registered so an empty folder
/// is never added by itself.
Future<void> syncIosDocumentsOnChange(
  Bridge bridge, {
  required bool hasFiles,
}) async {
  if (hasFiles) {
    await rescanIosLibrary(bridge);
    return;
  }
  final AppSettings settings = await bridge.settings();
  if (settings.libraryFolders.contains(iosDocumentsFolder)) {
    await bridge.rescanLibrary();
  }
}

/// Cold-start check for audio files copied into `On My iPhone → Azurose` while the app was not
/// running: if `Documents/` holds audio and is not registered yet, registers and scans it.
Future<void> syncIosDocumentsOnColdStart(Bridge bridge) async {
  final bool? hasFiles = await IosPlatform.iosDocumentsHasAudio();
  if (hasFiles != true) {
    return;
  }
  final AppSettings settings = await bridge.settings();
  if (!settings.libraryFolders.contains(iosDocumentsFolder)) {
    await scanIosDocuments(bridge);
  }
}

/// Removes a library [folder] with its tracks, and gives up the app's access to it.
Future<void> removeIosFolder(Bridge bridge, String folder) async {
  await bridge.removeLibraryFolder(folder);
  await IosPlatform.forgetIosMusicFolder(folder);
}
