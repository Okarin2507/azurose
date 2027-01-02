/// The persisted settings the UI reads and writes, mirroring the Rust `SettingsDto` field for
/// field (split out of `settings_models.dart` for the file-size rule, §3.8 Dart rule 3).
///
/// Every field round-trips: `saveSettings` applies the whole DTO onto fresh defaults in Rust,
/// so a field this model dropped would silently reset to its default on save. The PEQ profiles
/// are deliberately absent — they live behind the PEQ bridge methods, and the engine keeps
/// them (and its `extra` keys) authoritative over a save. UI-state fields (volume, library
/// sort/view, sidebar, recap markers, mini-player position, YTM panel state) are carried here
/// for the round-trip but never shown in Settings (UX_SPEC §6.6).
library;

import 'package:azurose/core/bridge/models/bridge_models.dart'
    show ColorSchemePreference;
import 'package:azurose/core/bridge/models/settings_models.dart'
    show
        DirectVolumeBridge,
        DisplayBackendPref,
        GpuPreference,
        ReplayGainMode,
        YtmQuality,
        YtmVideoMaxHeight;
import 'package:flutter/foundation.dart' show listEquals;

/// Sentinel for [AppSettings.copyWith] nullable fields: distinguishes "keep" from "set null".
const Object _unset = Object();

/// The full persisted settings snapshot (`native-settings.json` fields).
final class AppSettings {
  const AppSettings({
    required this.volume,
    required this.audioDevice,
    required this.librarySort,
    required this.replayGain,
    required this.libraryFolders,
    required this.minimizeToTray,
    required this.sidebarVisible,
    required this.showTitlebar,
    required this.crossfadeSeconds,
    required this.eqEnabled,
    required this.eqPreset,
    required this.eqGains,
    required this.watchFolders,
    required this.scanOnStartup,
    required this.autoReplayGain,
    required this.listeningStats,
    required this.recapPopups,
    required this.recapSeenMonth,
    required this.recapSeenYear,
    required this.accentFromCover,
    required this.colorScheme,
    required this.miniX,
    required this.miniY,
    required this.libraryView,
    required this.gpuPreference,
    required this.displayBackend,
    required this.enableAnimations,
    required this.directVolumeBridge,
    required this.enableTray,
    required this.enableDiscordRpc,
    required this.discordClientId,
    required this.discordFetchArtwork,
    required this.artworkItunes,
    required this.artworkDeezer,
    required this.artworkMusicbrainz,
    required this.artworkDiscogs,
    required this.discogsToken,
    required this.artistDeezer,
    required this.artistNetease,
    required this.artistTheaudiodb,
    required this.theaudiodbKey,
    required this.artistFanart,
    required this.fanartKey,
    required this.artistDiscogs,
    required this.lyricsLrclib,
    required this.lyricsNetease,
    required this.lyricsKugou,
    required this.lyricsOvh,
    required this.ytmEnabled,
    required this.ytmQuality,
    required this.ytmAutoplayRadio,
    required this.ytmDiscordButton,
    required this.ytmConnectBannerDismissed,
    required this.ytmVideoAutoplay,
    required this.ytmVideoMaxHeight,
    required this.ytmVideoPanelHidden,
    required this.ytmVideoPanelHintShown,
  });

  /// The core defaults (`AppSettings::default`): a fresh install's values, and the fake
  /// bridge's starting point in tests.
  factory AppSettings.defaults() => const AppSettings(
    volume: 0.5,
    audioDevice: 'auto',
    librarySort: 'added_desc',
    replayGain: ReplayGainMode.off,
    libraryFolders: <String>[],
    minimizeToTray: null,
    sidebarVisible: true,
    showTitlebar: true,
    crossfadeSeconds: 0,
    eqEnabled: false,
    eqPreset: 'FLAT',
    eqGains: <double>[],
    watchFolders: true,
    scanOnStartup: false,
    autoReplayGain: false,
    listeningStats: true,
    recapPopups: true,
    recapSeenMonth: '',
    recapSeenYear: 0,
    accentFromCover: true,
    colorScheme: ColorSchemePreference.system,
    miniX: null,
    miniY: null,
    libraryView: 'albums',
    gpuPreference: GpuPreference.igpu,
    displayBackend: DisplayBackendPref.auto,
    enableAnimations: true,
    directVolumeBridge: DirectVolumeBridge.virtualSink,
    enableTray: true,
    enableDiscordRpc: false,
    discordClientId: '',
    discordFetchArtwork: true,
    artworkItunes: true,
    artworkDeezer: true,
    artworkMusicbrainz: true,
    artworkDiscogs: false,
    discogsToken: '',
    artistDeezer: true,
    artistNetease: true,
    artistTheaudiodb: true,
    theaudiodbKey: '',
    artistFanart: true,
    fanartKey: '',
    artistDiscogs: false,
    lyricsLrclib: true,
    lyricsNetease: true,
    lyricsKugou: true,
    lyricsOvh: true,
    ytmEnabled: false,
    ytmQuality: YtmQuality.high,
    ytmAutoplayRadio: true,
    ytmDiscordButton: true,
    ytmConnectBannerDismissed: false,
    ytmVideoAutoplay: false,
    ytmVideoMaxHeight: YtmVideoMaxHeight.p1080,
    ytmVideoPanelHidden: false,
    ytmVideoPanelHintShown: false,
  );

  /// Last saved volume (UI state, §6.6: the live volume is the snapshot's).
  final double volume;
  final String audioDevice;

  /// UI state (§6.6): carried for the round-trip, never shown in Settings.
  final String librarySort;
  final ReplayGainMode replayGain;
  final List<String> libraryFolders;

  /// Close behavior: null = ask, true = minimize to tray, false = quit.
  final bool? minimizeToTray;

  /// UI state (§6.6): the Large rail's extended state.
  final bool sidebarVisible;
  final bool showTitlebar;
  final int crossfadeSeconds;

  /// Parametric EQ on/off (desktop meaning, ADR 0001 C1).
  final bool eqEnabled;

  /// Legacy graphic-EQ keys: kept and sanitised, no UI (UX_SPEC §6.7).
  final String eqPreset;
  final List<double> eqGains;
  final bool watchFolders;
  final bool scanOnStartup;
  final bool autoReplayGain;
  final bool listeningStats;
  final bool recapPopups;

  /// UI state (§6.6): which recap was last shown.
  final String recapSeenMonth;
  final int recapSeenYear;
  final bool accentFromCover;
  final ColorSchemePreference colorScheme;

  /// UI state (§6.6): the mini-player window position.
  final int? miniX;
  final int? miniY;

  /// UI state (§6.6): the last Library tab.
  final String libraryView;
  final GpuPreference gpuPreference;
  final DisplayBackendPref displayBackend;
  final bool enableAnimations;
  final DirectVolumeBridge directVolumeBridge;
  final bool enableTray;
  final bool enableDiscordRpc;

  /// File-only (environment override exists); no Settings control (UX_SPEC §6.2 group 7).
  final String discordClientId;
  final bool discordFetchArtwork;
  final bool artworkItunes;
  final bool artworkDeezer;
  final bool artworkMusicbrainz;
  final bool artworkDiscogs;
  final String discogsToken;
  final bool artistDeezer;
  final bool artistNetease;
  final bool artistTheaudiodb;
  final String theaudiodbKey;
  final bool artistFanart;
  final String fanartKey;
  final bool artistDiscogs;
  final bool lyricsLrclib;
  final bool lyricsNetease;
  final bool lyricsKugou;
  final bool lyricsOvh;

  /// YouTube Music settings (Settings → Online sources, WP10.2c; opt-in per D-31).
  final bool ytmEnabled;
  final YtmQuality ytmQuality;
  final bool ytmAutoplayRadio;
  final bool ytmDiscordButton;
  final bool ytmConnectBannerDismissed;
  final bool ytmVideoAutoplay;
  final YtmVideoMaxHeight ytmVideoMaxHeight;
  final bool ytmVideoPanelHidden;
  final bool ytmVideoPanelHintShown;

  AppSettings copyWith({
    double? volume,
    String? audioDevice,
    String? librarySort,
    ReplayGainMode? replayGain,
    List<String>? libraryFolders,
    Object? minimizeToTray = _unset,
    bool? sidebarVisible,
    bool? showTitlebar,
    int? crossfadeSeconds,
    bool? eqEnabled,
    String? eqPreset,
    List<double>? eqGains,
    bool? watchFolders,
    bool? scanOnStartup,
    bool? autoReplayGain,
    bool? listeningStats,
    bool? recapPopups,
    String? recapSeenMonth,
    int? recapSeenYear,
    bool? accentFromCover,
    ColorSchemePreference? colorScheme,
    Object? miniX = _unset,
    Object? miniY = _unset,
    String? libraryView,
    GpuPreference? gpuPreference,
    DisplayBackendPref? displayBackend,
    bool? enableAnimations,
    DirectVolumeBridge? directVolumeBridge,
    bool? enableTray,
    bool? enableDiscordRpc,
    String? discordClientId,
    bool? discordFetchArtwork,
    bool? artworkItunes,
    bool? artworkDeezer,
    bool? artworkMusicbrainz,
    bool? artworkDiscogs,
    String? discogsToken,
    bool? artistDeezer,
    bool? artistNetease,
    bool? artistTheaudiodb,
    String? theaudiodbKey,
    bool? artistFanart,
    String? fanartKey,
    bool? artistDiscogs,
    bool? lyricsLrclib,
    bool? lyricsNetease,
    bool? lyricsKugou,
    bool? lyricsOvh,
    bool? ytmEnabled,
    YtmQuality? ytmQuality,
    bool? ytmAutoplayRadio,
    bool? ytmDiscordButton,
    bool? ytmConnectBannerDismissed,
    bool? ytmVideoAutoplay,
    YtmVideoMaxHeight? ytmVideoMaxHeight,
    bool? ytmVideoPanelHidden,
    bool? ytmVideoPanelHintShown,
  }) => AppSettings(
    volume: volume ?? this.volume,
    audioDevice: audioDevice ?? this.audioDevice,
    librarySort: librarySort ?? this.librarySort,
    replayGain: replayGain ?? this.replayGain,
    libraryFolders: libraryFolders ?? this.libraryFolders,
    minimizeToTray: identical(minimizeToTray, _unset)
        ? this.minimizeToTray
        : minimizeToTray as bool?,
    sidebarVisible: sidebarVisible ?? this.sidebarVisible,
    showTitlebar: showTitlebar ?? this.showTitlebar,
    crossfadeSeconds: crossfadeSeconds ?? this.crossfadeSeconds,
    eqEnabled: eqEnabled ?? this.eqEnabled,
    eqPreset: eqPreset ?? this.eqPreset,
    eqGains: eqGains ?? this.eqGains,
    watchFolders: watchFolders ?? this.watchFolders,
    scanOnStartup: scanOnStartup ?? this.scanOnStartup,
    autoReplayGain: autoReplayGain ?? this.autoReplayGain,
    listeningStats: listeningStats ?? this.listeningStats,
    recapPopups: recapPopups ?? this.recapPopups,
    recapSeenMonth: recapSeenMonth ?? this.recapSeenMonth,
    recapSeenYear: recapSeenYear ?? this.recapSeenYear,
    accentFromCover: accentFromCover ?? this.accentFromCover,
    colorScheme: colorScheme ?? this.colorScheme,
    miniX: identical(miniX, _unset) ? this.miniX : miniX as int?,
    miniY: identical(miniY, _unset) ? this.miniY : miniY as int?,
    libraryView: libraryView ?? this.libraryView,
    gpuPreference: gpuPreference ?? this.gpuPreference,
    displayBackend: displayBackend ?? this.displayBackend,
    enableAnimations: enableAnimations ?? this.enableAnimations,
    directVolumeBridge: directVolumeBridge ?? this.directVolumeBridge,
    enableTray: enableTray ?? this.enableTray,
    enableDiscordRpc: enableDiscordRpc ?? this.enableDiscordRpc,
    discordClientId: discordClientId ?? this.discordClientId,
    discordFetchArtwork: discordFetchArtwork ?? this.discordFetchArtwork,
    artworkItunes: artworkItunes ?? this.artworkItunes,
    artworkDeezer: artworkDeezer ?? this.artworkDeezer,
    artworkMusicbrainz: artworkMusicbrainz ?? this.artworkMusicbrainz,
    artworkDiscogs: artworkDiscogs ?? this.artworkDiscogs,
    discogsToken: discogsToken ?? this.discogsToken,
    artistDeezer: artistDeezer ?? this.artistDeezer,
    artistNetease: artistNetease ?? this.artistNetease,
    artistTheaudiodb: artistTheaudiodb ?? this.artistTheaudiodb,
    theaudiodbKey: theaudiodbKey ?? this.theaudiodbKey,
    artistFanart: artistFanart ?? this.artistFanart,
    fanartKey: fanartKey ?? this.fanartKey,
    artistDiscogs: artistDiscogs ?? this.artistDiscogs,
    lyricsLrclib: lyricsLrclib ?? this.lyricsLrclib,
    lyricsNetease: lyricsNetease ?? this.lyricsNetease,
    lyricsKugou: lyricsKugou ?? this.lyricsKugou,
    lyricsOvh: lyricsOvh ?? this.lyricsOvh,
    ytmEnabled: ytmEnabled ?? this.ytmEnabled,
    ytmQuality: ytmQuality ?? this.ytmQuality,
    ytmAutoplayRadio: ytmAutoplayRadio ?? this.ytmAutoplayRadio,
    ytmDiscordButton: ytmDiscordButton ?? this.ytmDiscordButton,
    ytmConnectBannerDismissed:
        ytmConnectBannerDismissed ?? this.ytmConnectBannerDismissed,
    ytmVideoAutoplay: ytmVideoAutoplay ?? this.ytmVideoAutoplay,
    ytmVideoMaxHeight: ytmVideoMaxHeight ?? this.ytmVideoMaxHeight,
    ytmVideoPanelHidden: ytmVideoPanelHidden ?? this.ytmVideoPanelHidden,
    ytmVideoPanelHintShown:
        ytmVideoPanelHintShown ?? this.ytmVideoPanelHintShown,
  );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is AppSettings &&
          volume == other.volume &&
          audioDevice == other.audioDevice &&
          librarySort == other.librarySort &&
          replayGain == other.replayGain &&
          listEquals(libraryFolders, other.libraryFolders) &&
          minimizeToTray == other.minimizeToTray &&
          sidebarVisible == other.sidebarVisible &&
          showTitlebar == other.showTitlebar &&
          crossfadeSeconds == other.crossfadeSeconds &&
          eqEnabled == other.eqEnabled &&
          eqPreset == other.eqPreset &&
          listEquals(eqGains, other.eqGains) &&
          watchFolders == other.watchFolders &&
          scanOnStartup == other.scanOnStartup &&
          autoReplayGain == other.autoReplayGain &&
          listeningStats == other.listeningStats &&
          recapPopups == other.recapPopups &&
          recapSeenMonth == other.recapSeenMonth &&
          recapSeenYear == other.recapSeenYear &&
          accentFromCover == other.accentFromCover &&
          colorScheme == other.colorScheme &&
          miniX == other.miniX &&
          miniY == other.miniY &&
          libraryView == other.libraryView &&
          gpuPreference == other.gpuPreference &&
          displayBackend == other.displayBackend &&
          enableAnimations == other.enableAnimations &&
          directVolumeBridge == other.directVolumeBridge &&
          enableTray == other.enableTray &&
          enableDiscordRpc == other.enableDiscordRpc &&
          discordClientId == other.discordClientId &&
          discordFetchArtwork == other.discordFetchArtwork &&
          artworkItunes == other.artworkItunes &&
          artworkDeezer == other.artworkDeezer &&
          artworkMusicbrainz == other.artworkMusicbrainz &&
          artworkDiscogs == other.artworkDiscogs &&
          discogsToken == other.discogsToken &&
          artistDeezer == other.artistDeezer &&
          artistNetease == other.artistNetease &&
          artistTheaudiodb == other.artistTheaudiodb &&
          theaudiodbKey == other.theaudiodbKey &&
          artistFanart == other.artistFanart &&
          fanartKey == other.fanartKey &&
          artistDiscogs == other.artistDiscogs &&
          lyricsLrclib == other.lyricsLrclib &&
          lyricsNetease == other.lyricsNetease &&
          lyricsKugou == other.lyricsKugou &&
          lyricsOvh == other.lyricsOvh &&
          ytmEnabled == other.ytmEnabled &&
          ytmQuality == other.ytmQuality &&
          ytmAutoplayRadio == other.ytmAutoplayRadio &&
          ytmDiscordButton == other.ytmDiscordButton &&
          ytmConnectBannerDismissed == other.ytmConnectBannerDismissed &&
          ytmVideoAutoplay == other.ytmVideoAutoplay &&
          ytmVideoMaxHeight == other.ytmVideoMaxHeight &&
          ytmVideoPanelHidden == other.ytmVideoPanelHidden &&
          ytmVideoPanelHintShown == other.ytmVideoPanelHintShown;

  @override
  int get hashCode => Object.hashAll(<Object?>[
    volume,
    audioDevice,
    librarySort,
    replayGain,
    Object.hashAll(libraryFolders),
    minimizeToTray,
    sidebarVisible,
    showTitlebar,
    crossfadeSeconds,
    eqEnabled,
    eqPreset,
    Object.hashAll(eqGains),
    watchFolders,
    scanOnStartup,
    autoReplayGain,
    listeningStats,
    recapPopups,
    recapSeenMonth,
    recapSeenYear,
    accentFromCover,
    colorScheme,
    miniX,
    miniY,
    libraryView,
    gpuPreference,
    displayBackend,
    enableAnimations,
    directVolumeBridge,
    enableTray,
    enableDiscordRpc,
    discordClientId,
    discordFetchArtwork,
    artworkItunes,
    artworkDeezer,
    artworkMusicbrainz,
    artworkDiscogs,
    discogsToken,
    artistDeezer,
    artistNetease,
    artistTheaudiodb,
    theaudiodbKey,
    artistFanart,
    fanartKey,
    artistDiscogs,
    lyricsLrclib,
    lyricsNetease,
    lyricsKugou,
    lyricsOvh,
    ytmEnabled,
    ytmQuality,
    ytmAutoplayRadio,
    ytmDiscordButton,
    ytmConnectBannerDismissed,
    ytmVideoAutoplay,
    ytmVideoMaxHeight,
    ytmVideoPanelHidden,
    ytmVideoPanelHintShown,
  ]);
}
