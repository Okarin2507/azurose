/// "Add music" (UX_SPEC §4.10, §8.1 S2): the one entry point every Library
/// surface uses.
///
/// Desktop opens the folder picker directly. iOS has two system pickers, one
/// for folders and one for files, so a bottom sheet asks which one first.
library;

import 'dart:async';

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

enum _IosSource { folder, files }

/// Asks for music folders (or files on iOS) and scans them; failures surface as snackbars.
Future<void> addMusic(BuildContext context, WidgetRef ref) async {
  final AppLocalizations l10n = AppLocalizations.of(context);
  final LibraryPlaybackController playback = ref.read(libraryPlaybackProvider);
  final PlatformCapabilities capabilities = ref.read(capabilitiesProvider);
  if (capabilities.isAndroid) {
    await playback.requestAndroidMusicAccess(
      deniedText: l10n.settingsAndroidMusicAccessDenied,
      refreshFailedText: l10n.settingsAndroidMusicRefreshFailed,
    );
    return;
  }
  if (capabilities.isIos) {
    final _IosSource? source = await showAzuroseBottomSheet<_IosSource>(
      context,
      useRootNavigator: true,
      maxHeightFraction: 0.5,
      builder: (BuildContext sheetContext) => Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          ListTile(
            leading: const Icon(AzuroseIcons.musicNote),
            title: Text(l10n.settingsAddFiles),
            onTap: () => Navigator.pop(sheetContext, _IosSource.files),
          ),
          ListTile(
            leading: const Icon(AzuroseIcons.folderOpen),
            title: Text(l10n.settingsIosChooseFolder),
            onTap: () => Navigator.pop(sheetContext, _IosSource.folder),
          ),
        ],
      ),
    );
    if (source == null) {
      return;
    }
    if (source == _IosSource.files) {
      await playback.pickAndImportIosFiles(
        failureText: l10n.libraryAddFilesFailed,
        unavailableText: l10n.libraryAddMusicUnavailable,
      );
      return;
    }
  }
  await playback.pickAndScanMusicFolders(
    failureText: l10n.libraryAddMusicFailed,
    unavailableText: l10n.libraryAddMusicUnavailable,
  );
}

/// Picks individual audio files on desktop and scans them into the library.
Future<void> addMusicFiles(BuildContext context, WidgetRef ref) async {
  final AppLocalizations l10n = AppLocalizations.of(context);
  await ref
      .read(libraryPlaybackProvider)
      .pickAndScanMusicFiles(
        failureText: l10n.libraryAddFilesFailed,
        unavailableText: l10n.libraryAddMusicUnavailable,
      );
}
