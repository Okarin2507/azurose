/// Settings → Library (UX_SPEC §6.2 group 4): library folders with remove per row, folder
/// watching, scan on startup and rescan.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_documents.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:flutter/services.dart';
import 'package:azurose/features/settings/application/settings_search_controller.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_action_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_text_entry_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Library group section.
class LibrarySection extends ConsumerStatefulWidget {
  const LibrarySection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  @override
  ConsumerState<LibrarySection> createState() => _LibrarySectionState();
}

class _LibrarySectionState extends ConsumerState<LibrarySection> {
  Set<String> _lostIosRoots = const <String>{};

  @override
  void initState() {
    super.initState();
    unawaited(_refreshLostIosRoots());
  }

  Future<void> _refreshLostIosRoots() async {
    if (!ref.read(capabilitiesProvider).isIos) {
      return;
    }
    final List<String>? lost = await IosPlatform.iosLostRoots();
    if (mounted && lost != null) {
      setState(() => _lostIosRoots = lost.toSet());
    }
  }

  Future<void> _addPaths(
    BuildContext context,
    WidgetRef ref, {
    required bool folders,
  }) async {
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    List<String> paths;
    try {
      paths = folders
          ? await actions.pickFolders()
          : await actions.pickMusicFiles();
    } on PickerUnavailable {
      // No portal on this host: the typed-path dialog is the fallback (WP5.5 flow).
      if (!context.mounted) {
        return;
      }
      final AppLocalizations l10n = AppLocalizations.of(context);
      final String title = folders
          ? l10n.settingsAddFolders
          : l10n.settingsAddFiles;
      final String? path = await SettingsTextEntryDialog.show(
        context,
        title: title,
        label: l10n.settingsFilePath,
        confirmLabel: title,
      );
      if (path == null) {
        return;
      }
      paths = <String>[path];
    } on Object catch (error) {
      // A picker failure that is not "unavailable" (review r1): say so instead of
      // silently doing nothing.
      debugPrint('LibrarySection picker failed: $error');
      if (context.mounted) {
        showSettingsPickerFailure(
          context,
          () => _addPaths(context, ref, folders: folders),
        );
      }
      return;
    }
    if (paths.isEmpty || !context.mounted) {
      return;
    }
    await runSettingsSave(
      context,
      () => folders ? actions.addFolders(paths) : actions.addFiles(paths),
    );
  }

  /// iOS "Choose folder…" / "Add files…": the Swift document picker returns
  /// security-scoped roots, or copies the files into the Documents folder; the
  /// folders are added through `scanFolders` and the settings re-read so the
  /// folder list updates at once (WP9.6/WP9.7).
  Future<void> _addFromIos(
    BuildContext context,
    WidgetRef ref, {
    required bool folders,
  }) async {
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final List<String> paths;
    try {
      paths = folders
          ? await actions.pickIosFolders()
          : await actions.pickIosFiles();
    } on PickerUnavailable {
      if (!context.mounted) {
        return;
      }
      final AppLocalizations l10n = AppLocalizations.of(context);
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(l10n.libraryAddMusicUnavailable)));
      return;
    } on Object catch (error) {
      debugPrint('LibrarySection iOS picker failed: $error');
      if (context.mounted) {
        showSettingsPickerFailure(
          context,
          () => _addFromIos(context, ref, folders: folders),
          detail: IosPlatform.pickerErrorCode(error),
        );
      }
      return;
    }
    if (paths.isEmpty || !context.mounted) {
      return;
    }
    await runSettingsSave(
      context,
      () => folders ? actions.addFolders(paths) : actions.addIosDocuments(),
    );
    await _refreshLostIosRoots();
  }

  Future<void> _copyIosLog(BuildContext context) async {
    final String? logText = await IosPlatform.iosDiagnosticsLog();
    if (!context.mounted) {
      return;
    }
    final AppLocalizations l10n = AppLocalizations.of(context);
    if (logText == null || logText.trim().isEmpty) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(l10n.settingsIosLogEmpty)));
      return;
    }
    await Clipboard.setData(ClipboardData(text: logText));
    if (!context.mounted) {
      return;
    }
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(l10n.settingsIosLogCopied)));
  }

  Future<void> _requestAndroidAccess(
    BuildContext context,
    WidgetRef ref,
  ) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AndroidAudioAccessResult result = await ref
        .read(settingsControllerProvider.notifier)
        .ensureAndroidAudioAccess();
    if (!context.mounted || result == AndroidAudioAccessResult.granted) {
      return;
    }
    final String message = result == AndroidAudioAccessResult.denied
        ? l10n.settingsAndroidMusicAccessDenied
        : l10n.settingsAndroidMusicRefreshFailed;
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(message)));
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final PlatformCapabilities capabilities = ref.watch(capabilitiesProvider);
    final bool ios = capabilities.isIos;
    // Capability-hidden rows disappear from the whole group page too (not only
    // the search index): the canonical visible set comes from the catalogue.
    final Set<String> visible =
        widget.onlyRowIds ??
        visibleRows(
          SettingsGroupId.library,
          capabilities,
          ref.watch(
            snapshotProvider.select(
              (AppSnapshot? s) => s?.platform ?? const PlatformState.empty(),
            ),
          ),
          ytmCompiled: ref.watch(
            projectionProvider.select(
              (ProjectionState state) => state.ytmCompiled,
            ),
          ),
        ).map((SettingsRowDef row) => row.id).toSet();
    bool show(String id) => visible.contains(id);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (show('androidPermissions'))
          SettingsActionRow(
            title: l10n.settingsAndroidMusicAccess,
            description: l10n.settingsAndroidMusicAccessDescription,
            actionLabel: l10n.settingsAndroidMusicAccessAction,
            onPressed: () => _requestAndroidAccess(context, ref),
          ),
        if (show('libraryFolders')) ...<Widget>[
          ListTile(
            title: Text(l10n.settingsLibraryFolders),
            subtitle: Text(
              ios
                  ? l10n.settingsIosDocumentsHint
                  : l10n.settingsLibraryFoldersDescription,
            ),
          ),
          for (final String folder in widget.settings.libraryFolders)
            ListTile(
              title: Text(libraryFolderLabel(l10n, folder)),
              subtitle: ios && _lostIosRoots.contains(folder)
                  ? Text(
                      l10n.settingsIosFolderAccessLost,
                      style: TextStyle(
                        color: Theme.of(context).colorScheme.error,
                      ),
                    )
                  : null,
              // The app's own folder on iOS always belongs to the library.
              trailing: folder == iosDocumentsFolder
                  ? null
                  : Row(
                      mainAxisSize: MainAxisSize.min,
                      children: <Widget>[
                        if (ios && _lostIosRoots.contains(folder))
                          TextButton(
                            onPressed: () =>
                                _addFromIos(context, ref, folders: true),
                            child: Text(l10n.settingsIosReconnectFolder),
                          ),
                        IconButton(
                          icon: const Icon(AzuroseIcons.close),
                          tooltip: l10n.settingsRemoveFolder,
                          onPressed: () async {
                            await runSettingsSave(
                              context,
                              () => actions.removeFolder(folder),
                            );
                            await _refreshLostIosRoots();
                          },
                        ),
                      ],
                    ),
            ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
            child: Wrap(
              spacing: 8,
              runSpacing: 8,
              children: <Widget>[
                FilledButton.tonal(
                  onPressed: () => ios
                      ? _addFromIos(context, ref, folders: true)
                      : _addPaths(context, ref, folders: true),
                  child: Text(
                    ios
                        ? l10n.settingsIosChooseFolder
                        : l10n.settingsAddFolders,
                  ),
                ),
                FilledButton.tonal(
                  onPressed: () => ios
                      ? _addFromIos(context, ref, folders: false)
                      : _addPaths(context, ref, folders: false),
                  child: Text(l10n.settingsAddFiles),
                ),
                if (ios)
                  OutlinedButton(
                    onPressed: () => _copyIosLog(context),
                    child: Text(l10n.settingsIosCopyLog),
                  ),
              ],
            ),
          ),
        ],
        if (show('watchFolders'))
          SettingsSwitchRow(
            title: l10n.settingsWatchFolders,
            description: l10n.settingsWatchFoldersDescription,
            value: widget.settings.watchFolders,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(watchFolders: value),
              ),
            ),
          ),
        if (show('scanOnStartup'))
          SettingsSwitchRow(
            title: l10n.settingsScanOnStartup,
            description: l10n.settingsScanOnStartupDescription,
            value: widget.settings.scanOnStartup,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(scanOnStartup: value),
              ),
            ),
          ),
        if (show('rescanLibrary'))
          SettingsActionRow(
            title: l10n.settingsRescanLibrary,
            description: l10n.settingsRescanLibraryDescription,
            actionLabel: l10n.settingsRescanLibrary,
            onPressed: () => runSettingsSave(context, actions.rescanLibrary),
          ),
      ],
    );
  }
}
