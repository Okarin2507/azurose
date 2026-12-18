/// The localized title and one-line description of every settings row (UX_SPEC §10.5), plus
/// the group titles and the search over them (§4.8: the index is the ARB label, description
/// and keyword list per row, matched in Dart with no engine call).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/settings/application/about_shortcuts_controller.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/application/settings_search_controller.dart';

/// A row's localized label and one-line description of its effect.
typedef SettingsRowText = ({String title, String description});

/// The title of [group] (UX_SPEC §6.1).
String settingsGroupTitle(AppLocalizations l10n, SettingsGroupId group) =>
    switch (group) {
      SettingsGroupId.playback => l10n.settingsGroupPlayback,
      SettingsGroupId.audioOutput => l10n.settingsGroupAudioOutput,
      SettingsGroupId.equalizer => l10n.settingsGroupEqualizer,
      SettingsGroupId.library => l10n.settingsGroupLibrary,
      SettingsGroupId.appearance => l10n.settingsGroupAppearance,
      SettingsGroupId.online => l10n.settingsGroupOnline,
      SettingsGroupId.integrations => l10n.settingsGroupIntegrations,
      SettingsGroupId.history => l10n.settingsGroupHistory,
      SettingsGroupId.backup => l10n.settingsGroupBackup,
      SettingsGroupId.advanced => l10n.settingsGroupAdvanced,
      SettingsGroupId.about => l10n.settingsGroupAbout,
    };

/// The one-line summary of [group] shown in the compact index (UX_SPEC §6.1).
String settingsGroupSummary(AppLocalizations l10n, SettingsGroupId group) =>
    switch (group) {
      SettingsGroupId.playback => l10n.settingsGroupPlaybackSummary,
      SettingsGroupId.audioOutput => l10n.settingsGroupAudioOutputSummary,
      SettingsGroupId.equalizer => l10n.settingsGroupEqualizerSummary,
      SettingsGroupId.library => l10n.settingsGroupLibrarySummary,
      SettingsGroupId.appearance => l10n.settingsGroupAppearanceSummary,
      SettingsGroupId.online => l10n.settingsGroupOnlineSummary,
      SettingsGroupId.integrations => l10n.settingsGroupIntegrationsSummary,
      SettingsGroupId.history => l10n.settingsGroupHistorySummary,
      SettingsGroupId.backup => l10n.settingsGroupBackupSummary,
      SettingsGroupId.advanced => l10n.settingsGroupAdvancedSummary,
      SettingsGroupId.about => l10n.settingsGroupAboutSummary,
    };

/// The localized [SettingsRowText] for a catalogue row id.
///
/// [capabilities] lets the iOS library folder row show the Files/Documents
/// guidance in Settings search; other rows and hosts keep the same copy.
SettingsRowText settingsRowText(
  AppLocalizations l10n,
  String rowId, {
  PlatformCapabilities? capabilities,
}) => switch (rowId) {
      'replayGain' => (
        title: l10n.settingsReplayGain,
        description: l10n.settingsReplayGainDescription,
      ),
      'crossfade' => (
        title: l10n.settingsCrossfade,
        description: l10n.settingsCrossfadeDescription,
      ),
      'autoReplayGain' => (
        title: l10n.settingsAutoReplayGain,
        description: l10n.settingsAutoReplayGainDescription,
      ),
      'scanReplayGain' => (
        title: l10n.settingsScanReplayGainNow,
        description: l10n.settingsScanReplayGainNowDescription,
      ),
      'outputDevice' => (
        title: l10n.settingsOutputDevice,
        description: l10n.settingsOutputDeviceDescription,
      ),
      'directVolumeBridge' => (
        title: l10n.settingsDirectVolumeBridge,
        description: l10n.settingsDirectVolumeBridgeDescription,
      ),
      'eqEnabled' => (
        title: l10n.settingsEqualizer,
        description: l10n.settingsEqualizerDescription,
      ),
      'peqProfile' => (
        title: l10n.settingsPeqProfile,
        description: l10n.settingsEqualizerDescription,
      ),
      'peqPreamp' => (
        title: l10n.settingsPeqPreamp,
        description: l10n.settingsPeqAutoPreampDescription,
      ),
      'peqBands' => (
        title: l10n.settingsPeqBand(1),
        description: l10n.settingsEqualizerDescription,
      ),
      'libraryFolders' => (
        title: l10n.settingsLibraryFolders,
        description: capabilities?.isIos ?? false
            ? l10n.settingsIosDocumentsHint
            : l10n.settingsLibraryFoldersDescription,
      ),
      'androidPermissions' => (
        title: l10n.settingsAndroidMusicAccess,
        description: l10n.settingsAndroidMusicAccessDescription,
      ),
      'watchFolders' => (
        title: l10n.settingsWatchFolders,
        description: l10n.settingsWatchFoldersDescription,
      ),
      'scanOnStartup' => (
        title: l10n.settingsScanOnStartup,
        description: l10n.settingsScanOnStartupDescription,
      ),
      'rescanLibrary' => (
        title: l10n.settingsRescanLibrary,
        description: l10n.settingsRescanLibraryDescription,
      ),
      'colorScheme' => (
        title: l10n.settingsTheme,
        description: l10n.settingsThemeDescription,
      ),
      'accentFromCover' => (
        title: l10n.settingsAccentFromCover,
        description: l10n.settingsAccentFromCoverDescription,
      ),
      'enableAnimations' => (
        title: l10n.settingsEnableAnimations,
        description: l10n.settingsEnableAnimationsDescription,
      ),
      'showTitlebar' => (
        title: l10n.settingsShowTitlebar,
        description: l10n.settingsShowTitlebarDescription,
      ),
      'language' => (
        title: l10n.settingsLanguage,
        description: l10n.settingsLanguageDescription,
      ),
      'artworkItunes' => (
        title: l10n.settingsArtworkItunes,
        description: l10n.settingsArtworkProvidersDescription,
      ),
      'artworkDeezer' => (
        title: l10n.settingsArtworkDeezer,
        description: l10n.settingsArtworkProvidersDescription,
      ),
      'artworkMusicbrainz' => (
        title: l10n.settingsArtworkMusicbrainz,
        description: l10n.settingsArtworkProvidersDescription,
      ),
      'artworkDiscogs' => (
        title: l10n.settingsArtworkDiscogs,
        description: l10n.settingsArtworkProvidersDescription,
      ),
      'resyncCovers' => (
        title: l10n.settingsResyncCovers,
        description: l10n.settingsResyncCoversDescription,
      ),
      'artistDeezer' => (
        title: l10n.settingsArtistDeezer,
        description: l10n.settingsArtistPicturesDescription,
      ),
      'artistNetease' => (
        title: l10n.settingsArtistNetease,
        description: l10n.settingsArtistPicturesDescription,
      ),
      'artistTheaudiodb' => (
        title: l10n.settingsArtistTheaudiodb,
        description: l10n.settingsArtistPicturesDescription,
      ),
      'artistFanart' => (
        title: l10n.settingsArtistFanart,
        description: l10n.settingsArtistPicturesDescription,
      ),
      'artistDiscogs' => (
        title: l10n.settingsArtistDiscogs,
        description: l10n.settingsArtistPicturesDescription,
      ),
      'refreshArtistPictures' => (
        title: l10n.settingsRefreshArtistPictures,
        description: l10n.settingsRefreshArtistPicturesDescription,
      ),
      'lyricsLrclib' => (
        title: l10n.settingsLyricsLrclib,
        description: l10n.settingsLyricsProvidersDescription,
      ),
      'lyricsNetease' => (
        title: l10n.settingsLyricsNetease,
        description: l10n.settingsLyricsProvidersDescription,
      ),
      'lyricsKugou' => (
        title: l10n.settingsLyricsKugou,
        description: l10n.settingsLyricsProvidersDescription,
      ),
      'lyricsOvh' => (
        title: l10n.settingsLyricsOvh,
        description: l10n.settingsLyricsProvidersDescription,
      ),
      'lyricsBatch' => (
        title: l10n.lyricsBatchOpen,
        description: l10n.lyricsBatchOpenDescription,
      ),
      'apiKeys' => (
        title: l10n.settingsApiKeys,
        description: l10n.settingsApiKeysDescription,
      ),
      'ytmEnabled' => (
        title: l10n.settingsYtmEnable,
        description: l10n.settingsYtmEnableDescription,
      ),
      'ytmAccount' => (
        title: l10n.settingsYtmAccount,
        description: l10n.settingsYtmAccountDescription,
      ),
      'ytmQuality' => (
        title: l10n.settingsYtmQuality,
        description: l10n.settingsYtmQualityDescription,
      ),
      'ytmAutoplayRadio' => (
        title: l10n.settingsYtmAutoplayRadio,
        description: l10n.settingsYtmAutoplayRadioDescription,
      ),
      'ytmVideoMaxHeight' => (
        title: l10n.settingsYtmVideoMaxHeight,
        description: l10n.settingsYtmVideoMaxHeightDescription,
      ),
      'ytmVideoAutoplay' => (
        title: l10n.settingsYtmVideoAutoplay,
        description: l10n.settingsYtmVideoAutoplayDescription,
      ),
      'ytmDiscordButton' => (
        title: l10n.settingsYtmDiscordButton,
        description: l10n.settingsYtmDiscordButtonDescription,
      ),
      'enableTray' => (
        title: l10n.settingsEnableTray,
        description: l10n.settingsEnableTrayDescription,
      ),
      'minimizeToTray' => (
        title: l10n.settingsMinimizeToTray,
        description: l10n.settingsMinimizeToTrayDescription,
      ),
      'enableDiscordRpc' => (
        title: l10n.settingsEnableDiscordRpc,
        description: l10n.settingsEnableDiscordRpcDescription,
      ),
      'discordFetchArtwork' => (
        title: l10n.settingsDiscordFetchArtwork,
        description: l10n.settingsDiscordFetchArtworkDescription,
      ),
      'listeningStats' => (
        title: l10n.settingsListeningStats,
        description: l10n.settingsListeningStatsDescription,
      ),
      'recapPopups' => (
        title: l10n.settingsRecapPopups,
        description: l10n.settingsRecapPopupsDescription,
      ),
      'importHistory' => (
        title: l10n.settingsImportHistory,
        description: l10n.settingsImportHistoryDescription,
      ),
      'exportHistory' => (
        title: l10n.settingsExportHistory,
        description: l10n.settingsExportHistoryDescription,
      ),
      'clearHistory' => (
        title: l10n.settingsClearHistory,
        description: l10n.settingsClearHistoryDescription,
      ),
      'exportBackup' => (
        title: l10n.settingsExportBackup,
        description: l10n.settingsExportBackupDescription,
      ),
      'importBackup' => (
        title: l10n.settingsImportBackup,
        description: l10n.settingsImportBackupDescription,
      ),
      'gpuPreference' => (
        title: l10n.settingsGpuPreference,
        description: l10n.settingsAppliesAfterRestart,
      ),
      'displayBackend' => (
        title: l10n.settingsDisplayBackend,
        description: l10n.settingsAppliesAfterRestart,
      ),
      'aboutVersion' => (
        title: l10n.settingsAboutVersion(kAzuroseVersion),
        description: l10n.settingsAboutLicenseValue,
      ),
      'openSourceLicenses' => (
        title: l10n.settingsOpenSourceLicenses,
        description: l10n.settingsOpenSourceLicensesDescription,
      ),
      'projectLink' => (
        title: l10n.settingsProject,
        description: l10n.settingsProjectUrl,
      ),
      'keyboardShortcuts' => (
        title: l10n.settingsKeyboardShortcuts,
        description: l10n.settingsKeyboardShortcutsDescription,
      ),
      _ => (title: rowId, description: ''),
    };

/// The visible rows matching [query] across all groups, in catalogue order.
///
/// Rows hidden by capabilities are not indexed (UX_SPEC §4.8). An empty query matches
/// nothing; the browse view (group list) is what an empty field shows.
List<SettingsRowDef> searchSettingsRows({
  required String query,
  required AppLocalizations l10n,
  required PlatformCapabilities capabilities,
  required PlatformState platform,
  bool ytmCompiled = false,
}) {
  if (normalizeSettingsSearchText(query).isEmpty) {
    return const <SettingsRowDef>[];
  }
  return settingsCatalog
      .where((SettingsRowDef row) {
        if (!rowVisible(
          row,
          capabilities,
          platform,
          ytmCompiled: ytmCompiled,
        )) {
          return false;
        }
        final SettingsRowText text = settingsRowText(
          l10n,
          row.id,
          capabilities: capabilities,
        );
        final String haystack = <String>[
          text.title,
          text.description,
          settingsGroupTitle(l10n, row.group),
          ...row.keywords,
        ].join(' ');
        return settingsQueryMatches(query, haystack);
      })
      .toList(growable: false);
}
