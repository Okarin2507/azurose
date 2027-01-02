/// The `flutter_rust_bridge` implementation of [Bridge].
///
/// With its sibling bridge files (the library/online queries and the error
/// formatter), this is the **only** place outside generated code that imports
/// `src/rust` (§3.8 Dart rule 1). It maps the generated DTOs to the app
/// models in `bridge.dart`, so no widget or notifier ever sees a
/// `BridgeError` code, a `SnapshotDto` or an frb enum.
library;

import 'dart:io' show Platform;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/frb/frb_library_bridge.dart';
import 'package:azurose/core/bridge/frb/frb_online_bridge.dart';
import 'package:azurose/core/bridge/frb/frb_overlay_bridge.dart';
import 'package:azurose/core/bridge/frb/frb_pickers_bridge.dart';
import 'package:azurose/core/bridge/frb/frb_settings_bridge.dart';
import 'package:azurose/core/bridge/frb/frb_stats_bridge.dart';
import 'package:azurose/core/bridge/frb/frb_ytm_bridge.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust;
import 'package:azurose/src/rust/api/event.dart' as rust_event;
import 'package:azurose/src/rust/api/event/audio.dart' as rust_audio;
import 'package:azurose/src/rust/api/event/collections.dart'
    as rust_collections;
import 'package:azurose/src/rust/api/event/engine.dart' as rust_engine_event;
import 'package:azurose/src/rust/api/event/history.dart' as rust_history_event;
import 'package:azurose/src/rust/api/event/library.dart' as rust_library_event;
import 'package:azurose/src/rust/api/event/lyrics.dart' as rust_lyrics_event;
import 'package:azurose/src/rust/api/event/platform.dart' as rust_platform;
import 'package:azurose/src/rust/api/event/settings.dart'
    as rust_settings_event;
import 'package:azurose/src/rust/api/event/tags.dart' as rust_tags;
import 'package:azurose/src/rust/api/event/transport.dart' as rust_transport;
import 'package:azurose/src/rust/api/event/ytm.dart' as rust_ytm_event;
import 'package:azurose/src/rust/api/player.dart' as rust_player;
import 'package:azurose/src/rust/api/playlists.dart' as rust_playlists;
import 'package:azurose/src/rust/api/settings.dart' as rust_settings;
import 'package:azurose/src/rust/api/snapshot.dart' as rust_snapshot;
import 'package:azurose/src/rust/api/theme.dart' as rust_theme;
import 'package:azurose/src/rust/frb_generated.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;

part 'frb_dto.dart';
part 'frb_lyrics_dto.dart';
part 'frb_platform_dto.dart';
part 'frb_ytm_dto.dart';

/// The external library FRB loads for the current host.
///
/// iOS (WP9.3) statically links Rust into the `Runner` binary, so Dart must
/// resolve the bindings from the process image with `DynamicLibrary.process()`
/// via [ExternalLibrary.process] instead of the generated platform loader
/// (which expects a dynamic framework/dylib). Every other host returns null
/// and keeps the generated default loader unchanged.
ExternalLibrary? frbExternalLibraryFor({bool? isIos}) {
  final bool ios = isIos ?? Platform.isIOS;
  return ios ? ExternalLibrary.process(iKnowHowToUseIt: true) : null;
}

/// The production bridge: frb generated bindings behind the [Bridge] interface.
final class FrbBridge
    with
        FrbLibraryQueries,
        FrbOnlineBridge,
        FrbOverlayBridge,
        FrbPickersBridge,
        FrbSettingsBridge,
        FrbStatsBridge,
        FrbYtmBridge
    implements Bridge {
  bool _initialized = false;

  @override
  Future<BridgeInfo> init({
    String? appDir,
    bool silentBackend = false,
    List<String> openUris = const [],
  }) async {
    if (!_initialized) {
      await RustLib.init(externalLibrary: frbExternalLibraryFor());
      _initialized = true;
    }
    final rust.BridgeInfo info = await rust.init(
      appDir: appDir,
      silentBackend: silentBackend,
      openUris: openUris,
    );
    return BridgeInfo(
      appDir: info.appDir,
      backend: switch (info.backend) {
        rust.BridgeBackend.mpv => BridgeBackend.mpv,
        rust.BridgeBackend.silent => BridgeBackend.silent,
        rust.BridgeBackend.foreign => BridgeBackend.foreign,
      },
      reused: info.reused,
    );
  }

  @override
  Future<ThemeSetup> themeSetup() async {
    // I4: the stored preferences come straight from `native-settings.json`, so the first frame
    // does not wait for the coordinator (library load + audio setup). The app reads this once at
    // bootstrap; after that the live theme re-reads `colorPreferences()` on `Settings::Saved`
    // and takes the seed from the engine's `AccentPaletteChanged` events (WP5.1).
    final rust_theme.ColorPreferences prefs = await rust_theme
        .startupColorPreferences();
    // The seed is the default accent at bootstrap: no track is known to the
    // first frame yet. The snapshot's accent replaces it before playback
    // colours the shell.
    final rust_theme.CoverSeed seed = await rust_theme.coverSeed(
      accentFromCover: prefs.accentFromCover,
    );
    return ThemeSetup(
      seed: seed.seed,
      accentFromCover: prefs.accentFromCover,
      colorScheme: _colorSchemePreference(prefs.colorScheme),
    );
  }

  @override
  Future<ColorPreferences> colorPreferences() async {
    final rust_theme.ColorPreferences prefs = await rust_theme
        .colorPreferences();
    return ColorPreferences(
      accentFromCover: prefs.accentFromCover,
      colorScheme: _colorSchemePreference(prefs.colorScheme),
    );
  }

  @override
  Future<ShellSettings> shellSettings() async {
    final rust_settings.SettingsDto dto = await rust_settings.settings();
    return ShellSettings(
      showTitlebar: dto.showTitlebar,
      sidebarVisible: dto.sidebarVisible,
    );
  }

  @override
  Future<String?> trackCoverPath(String trackKey) =>
      rust_theme.trackCoverPath(trackKey: trackKey);

  @override
  Future<int?> imageSeed(String imagePath) async {
    final rust_theme.CoverSeed result = await rust_theme.coverSeed(
      coverPath: imagePath,
      accentFromCover: true,
    );
    return result.vivid ? (result.seed & 0x00FFFFFF) : null;
  }

  @override
  Stream<ProjectionEvent> events() => rust.events().map(_eventFromDto);

  @override
  Future<void> playAlbum(String albumKey, {int? start, bool? shuffle}) =>
      rust_player.playAlbum(albumKey: albumKey, start: start, shuffle: shuffle);

  @override
  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  }) => rust_player.playSource(
    source: rust.SourceDescriptor(
      kind: switch (kind) {
        PlaySourceKind.album => rust.SourceKind.album,
        PlaySourceKind.artist => rust.SourceKind.artist,
        PlaySourceKind.playlist => rust.SourceKind.playlist,
        PlaySourceKind.liked => rust.SourceKind.liked,
        PlaySourceKind.smartPlaylist => rust.SourceKind.smartPlaylist,
        PlaySourceKind.search => rust.SourceKind.search,
        PlaySourceKind.library => rust.SourceKind.library_,
      },
      title: title,
      key: key,
    ),
    trackKeys: trackKeys,
    start: start,
    shuffle: shuffle ? true : null,
  );

  @override
  Future<void> insertPlayNext(List<String> trackKeys) =>
      rust_player.insertPlayNext(trackKeys: trackKeys);

  @override
  Future<void> addToQueue(List<String> trackKeys) =>
      rust_player.addToQueue(trackKeys: trackKeys);

  @override
  Future<void> insertPlayNextAlbum(String albumKey) =>
      rust_player.insertPlayNextAlbum(albumKey: albumKey);

  @override
  Future<void> addAlbumToQueue(String albumKey) =>
      rust_player.addAlbumToQueue(albumKey: albumKey);

  @override
  Future<void> jumpToQueue({
    required QueueSection section,
    required int index,
  }) => rust_player.jumpToQueue(section: _queueSection(section), index: index);

  @override
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
  }) => rust_player.removeFromQueue(
    section: _queueSection(section),
    index: index,
  );

  @override
  Future<void> moveInQueue({
    required QueueSection fromSection,
    required int fromIndex,
    required QueueSection toSection,
    required int toIndex,
  }) => rust_player.moveInQueue(
    from: rust_player.QueueRefDto(
      section: _queueSection(fromSection),
      index: fromIndex,
    ),
    to: rust_player.QueueRefDto(
      section: _queueSection(toSection),
      index: toIndex,
    ),
  );

  @override
  Future<void> clearQueue(QueueClearScope scope) => rust_player.clearQueue(
    scope: switch (scope) {
      QueueClearScope.all => rust.QueueScope.all,
      QueueClearScope.playNext => rust.QueueScope.playNext,
      QueueClearScope.source => rust.QueueScope.source,
      QueueClearScope.upcoming => rust.QueueScope.upcoming,
    },
  );

  @override
  Future<void> undo(int token) => rust.undo(token: token);

  @override
  Future<void> deletePlaylist(int id) => rust_playlists.deletePlaylist(id: id);

  @override
  Future<void> deleteSmartPlaylist(int id) =>
      rust_playlists.deleteSmartPlaylist(id: id);

  @override
  Future<void> createPlaylistWithTracks({
    required String name,
    required List<String> trackIds,
  }) => rust_playlists.createPlaylistWithTracks(name: name, trackIds: trackIds);

  @override
  Future<void> togglePlayPause() =>
      rust_player.send(command: rust_player.EngineCommand.togglePlayPause);

  @override
  Future<void> next() =>
      rust_player.send(command: rust_player.EngineCommand.next);

  @override
  Future<void> previous() =>
      rust_player.send(command: rust_player.EngineCommand.previous);

  @override
  Future<void> toggleShuffle() =>
      rust_player.send(command: rust_player.EngineCommand.toggleShuffle);

  @override
  Future<void> cycleRepeat() =>
      rust_player.send(command: rust_player.EngineCommand.cycleRepeat);

  @override
  Future<void> toggleMute() =>
      rust_player.send(command: rust_player.EngineCommand.toggleMute);

  @override
  Future<void> rescanLibrary() =>
      rust_player.send(command: rust_player.EngineCommand.rescanLibrary);

  @override
  Future<void> cancelScan() =>
      rust_player.send(command: rust_player.EngineCommand.cancelScan);

  @override
  Future<void> seek(double seconds) => rust_player.seek(seconds: seconds);

  @override
  Future<void> setVolume(double volume) =>
      rust_player.setVolume(volume: volume);

  @override
  Future<void> setTickMode(TickMode mode) => rust_player.setTickMode(
    mode: switch (mode) {
      TickMode.active => rust.PlaybackTickMode.active,
      TickMode.unfocused => rust.PlaybackTickMode.unfocused,
      TickMode.paused => rust.PlaybackTickMode.paused,
    },
  );

  @override
  Future<void> shutdown() => rust.shutdown();

  @override
  Future<Map<String, String>> uiState() async {
    final List<rust_settings.UiStateEntryDto> entries = await rust_settings
        .uiState();
    return <String, String>{
      for (final rust_settings.UiStateEntryDto entry in entries)
        entry.key: entry.valueJson,
    };
  }

  @override
  Future<void> setUiState(Map<String, String?> patch) =>
      rust_settings.setUiState(
        patch: <rust_settings.UiStatePatchDto>[
          for (final MapEntry<String, String?> entry in patch.entries)
            rust_settings.UiStatePatchDto(
              key: entry.key,
              valueJson: entry.value,
            ),
        ],
      );

  @override
  Future<ZipArchiveSummary> inspectBackupZip(String path) async {
    final rust_playlists.ZipArchiveSummary summary = await rust_playlists
        .inspectBackupZip(path: path);
    return ZipArchiveSummary(
      playlists: summary.playlists,
      liked: summary.liked,
      smart: summary.smart,
      statsTracks: summary.statsTracks,
      listenFiles: summary.listenFiles,
      hasCollections: summary.hasCollections,
      hasStats: summary.hasStats,
      hasSettings: summary.hasSettings,
      isSinglePlaylistExport: summary.isSinglePlaylistExport,
    );
  }
}

ColorSchemePreference _colorSchemePreference(
  rust_settings.ColorSchemePref pref,
) => switch (pref) {
  rust_settings.ColorSchemePref.system => ColorSchemePreference.system,
  rust_settings.ColorSchemePref.dark => ColorSchemePreference.dark,
  rust_settings.ColorSchemePref.light => ColorSchemePreference.light,
};

rust_player.QueueSectionDto _queueSection(QueueSection section) =>
    switch (section) {
      QueueSection.playNext => rust_player.QueueSectionDto.playNext,
      QueueSection.source => rust_player.QueueSectionDto.source,
    };
