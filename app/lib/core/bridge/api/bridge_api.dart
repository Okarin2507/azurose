/// The bridge surface, split by domain so each interface file stays small.
///
/// [Bridge] composes the domain interfaces; `FrbBridge` implements them and tests implement
/// them with the fake. Every method is async and must not be called from a widget's `build`
/// (§3.8 Dart rule 2): the `application/` layer calls it and the projection store folds the
/// results.
library;

import 'package:azurose/core/bridge/models/bridge_models.dart';
import 'package:azurose/core/bridge/api/bridge_settings_api.dart';
import 'package:azurose/core/bridge/api/bridge_stats_api.dart';
import 'package:azurose/core/bridge/api/bridge_ytm_api.dart';
import 'package:azurose/core/bridge/models/collections_models.dart';
import 'package:azurose/core/bridge/models/event_models.dart';
import 'package:azurose/core/bridge/models/library_models.dart';
import 'package:azurose/core/bridge/models/lyrics_models.dart';
import 'package:azurose/core/bridge/models/online_models.dart';
import 'package:azurose/core/bridge/models/tag_models.dart';
import 'package:azurose/core/bridge/models/track_scope.dart';

/// Engine lifecycle and the attach stream.
abstract interface class EngineBridge {
  /// Starts the engine, or returns the one already running.
  Future<BridgeInfo> init({
    String? appDir,
    bool silentBackend = false,
    List<String> openUris = const [],
  });

  /// The colour preferences and the initial scheme seed, read before the first frame.
  ///
  /// Must not wait for the engine bootstrap (I4): the stored preferences come straight from the
  /// settings file. Changes after startup arrive as events and [colorPreferences].
  Future<ThemeSetup> themeSetup();

  /// The live colour preferences from the engine's settings (accent-from-cover
  /// and the colour-scheme preference), re-read after `Settings::Saved` so the
  /// running app re-themes without a restart (WP5.1).
  Future<ColorPreferences> colorPreferences();

  /// The shell's slice of the settings (`showTitlebar`, `sidebarVisible`).
  Future<ShellSettings> shellSettings();

  /// The cover thumbnail path for one track key, looked up from the track's
  /// album in the bridge (the playback `TrackRef` carries no cover path).
  Future<String?> trackCoverPath(String trackKey);

  /// Extracts a `0xRRGGBB` Material 3 seed from a local image file (e.g. desktop
  /// wallpaper) using Rust's palette extractor, or null when missing/grayscale.
  Future<int?> imageSeed(String imagePath);

  /// The attach stream: one snapshot item first, then sequenced events already filtered to
  /// `seq > snapshot.seq`; a lagging subscriber gets a resync item carrying a fresh snapshot.
  Stream<ProjectionEvent> events();

  /// Restores the state before the last undoable edit (the token from `UndoAvailable`).
  Future<void> undo(int token);

  /// Asks for a clean shutdown; `ShutdownComplete` arrives as the last event.
  Future<void> shutdown();

  /// The UI-state entries (GAP-U1) as a `ui.`-keyed map of JSON texts, sorted by key.
  ///
  /// Values are JSON text (a stored string keeps its quotes); decode with `dart:convert`.
  Future<Map<String, String>> uiState();

  /// Patches UI state (GAP-U1): a non-null value stores its JSON text, null deletes the key.
  ///
  /// Every key must start with `ui.`; an invalid key or JSON text is refused with the
  /// bridge's `InvalidArgument` and nothing is stored.
  Future<void> setUiState(Map<String, String?> patch);
}

/// Paged library queries, filters and the album ReplayGain scan.
abstract interface class LibraryBridge {
  /// One page of the album grid, in `sort`, with the tab's text/chip filter.
  Future<AlbumPage> albumsPage({
    LibrarySort sort = LibrarySort.addedDesc,
    AlbumFilter filter = const AlbumFilter(),
    required int offset,
    required int limit,
  });

  /// One page of the artist grid, in `sort`, with the tab's text filter.
  Future<ArtistPage> artistsPage({
    LibrarySort sort = LibrarySort.nameAsc,
    ArtistFilter filter = const ArtistFilter(),
    required int offset,
    required int limit,
  });

  /// One page of a track list. Album detail uses `TrackScope.album(key)` with the natural sort;
  /// the Tracks tab uses `TrackScope.all()` with its current sort and filter.
  Future<TrackPage> tracksPage({
    required TrackScope scope,
    LibrarySort sort = LibrarySort.nameAsc,
    TrackFilter filter = const TrackFilter(),
    required int offset,
    required int limit,
  });

  /// The capped global-search hits for [query] (UX_SPEC §4.5): tracks, albums,
  /// artists and matching playlists, folded and word-AND matched in Rust.
  Future<SearchResults> search(String query);

  /// Scans one album for ReplayGain and writes its tags (same events as the library-wide scan).
  Future<void> scanReplayGainAlbum(String albumKey);

  /// Library scan controls (UX_SPEC §7.1 "App").
  Future<void> rescanLibrary();
  Future<void> cancelScan();

  /// Adds [folders] to the configured library folders and scans all of them
  /// (`Library::ScanFolders`): onboarding's "Choose folders" and every
  /// "Add music" empty state send this after a successful pick.
  Future<void> scanFolders(List<String> folders);

  /// Opens the native music-folder picker (XDG portal on Linux) and returns
  /// the chosen folder paths; an empty list means the user cancelled.
  ///
  /// Platforms without a picker yet return an empty list (WP5.13 is Linux).
  Future<List<String>> pickMusicFolders();

  /// Deletes a custom or smart playlist; the engine announces an undo slot.
  Future<void> deletePlaylist(int id);
  Future<void> deleteSmartPlaylist(int id);

  /// Creates a custom playlist from track ids already in hand (WP5.4 "Save
  /// queue as playlist"); the engine validates/dedupes and announces
  /// `Collections::Updated`.
  Future<void> createPlaylistWithTracks({
    required String name,
    required List<String> trackIds,
  });

  /// Inspects a backup / single-playlist ZIP before importing it (GAP-B5, UX-D14):
  /// what the file holds and whether it is a single-playlist export.
  Future<ZipArchiveSummary> inspectBackupZip(String path);

  /// The whole collections file (favorites, custom and smart playlists) for the playlists
  /// destination and the O3 add-to-playlist picker (WP5.6).
  Future<CollectionsSnapshot> collections();

  /// Prunes the missing tracks the user confirmed in the O9 Review dialog (GAP-E5).
  Future<void> pruneMissing(List<String> roots);

  /// Removes albums from the library (Library::DeleteAlbums); the audio files stay (§8.3).
  Future<void> deleteAlbums(List<({String name, String artist})> albums);

  /// Creates a custom playlist (S5 "New playlist").
  Future<void> createPlaylist(String name);

  /// Renames a custom playlist.
  Future<void> renamePlaylist(int id, String name);

  /// Adds tracks to a playlist (O3 multi-track selection).
  Future<void> addTracksToPlaylist(int playlistId, List<String> trackIds);

  /// Toggles tracks in a playlist (O3 single-track selection).
  Future<void> togglePlaylistTracks(int playlistId, List<String> trackIds);

  /// Removes one track from one playlist.
  Future<void> removeTrackFromPlaylist(int playlistId, String trackId);

  /// Reorders one custom playlist (`Collections::SetPlaylistOrder`); [trackIds] is the shown order.
  Future<void> setPlaylistOrder(int playlistId, List<String> trackIds);

  /// Reorders Favorites (`Collections::SetLikedOrder`); [trackIds] is the shown order.
  Future<void> setLikedOrder(List<String> trackIds);

  /// Sets a custom playlist's cover from a local image (`Collections::SetPlaylistCover`).
  Future<void> setPlaylistCover({
    required int playlistId,
    required String imagePath,
  });

  /// Removes a custom playlist's cover (`Collections::RemovePlaylistCover`).
  Future<void> removePlaylistCover(int playlistId);

  /// Exports one playlist as M3U8 (`Playlists::ExportPlaylistM3u8`); [playlistId] is ignored
  /// for [PlaylistExportKind.liked].
  Future<void> exportPlaylistM3u8({
    required PlaylistExportKind kind,
    int? playlistId,
    required String dest,
  });

  /// Exports one custom playlist as a ZIP (`Playlists::ExportPlaylistZip`).
  Future<void> exportPlaylistZip({
    required int playlistId,
    required String dest,
  });

  /// Toggles tracks in Favorites (the full player's heart, "Add to favorites").
  Future<void> toggleLikeTracks(List<String> trackIds);

  /// Saves a smart playlist (S7); id 0 creates, an existing id updates in place.
  Future<void> saveSmartPlaylist(SmartPlaylistData playlist);

  /// Writes [edit] into every file in [paths] (Tags::Save, O5). The outcome arrives as
  /// `Tags::Saved`; [albumKey] lets the engine refresh that album's cached cover.
  Future<void> saveTags({
    required List<String> paths,
    String? albumKey,
    required TagEditDraft edit,
  });
}

/// Transport, queue and key-based scope playback commands.
abstract interface class PlayerBridge {
  /// Plays one album by its opaque key, in stored order, optionally starting at `start`.
  Future<void> playAlbum(String albumKey, {int? start, bool? shuffle});

  /// Starts a playback source from track keys; the engine resolves the keys.
  ///
  /// [kind], [title] and [key] build the engine's source descriptor. The list
  /// is a track-key list already in the app's hands (a page, a playlist, a
  /// selection): no whole-library list is ever built in Dart.
  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  });

  /// Inserts tracks at the front of "Play next" / appends them to the queue.
  Future<void> insertPlayNext(List<String> trackKeys);
  Future<void> addToQueue(List<String> trackKeys);

  /// The album-level variants build the album's tracks in Rust (GAP-B1).
  Future<void> insertPlayNextAlbum(String albumKey);
  Future<void> addAlbumToQueue(String albumKey);

  /// Jumps to, moves, removes or clears queue rows (O-15, WP5.4).
  Future<void> jumpToQueue({required QueueSection section, required int index});
  Future<void> moveInQueue({
    required QueueSection fromSection,
    required int fromIndex,
    required QueueSection toSection,
    required int toIndex,
  });
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
  });
  Future<void> clearQueue(QueueClearScope scope);

  /// One page of a queue section (WP5.4, O-15): at most 500 rows per call;
  /// `total` counts the whole section.
  Future<QueuePage> queuePage({
    required QueueSection section,
    required int offset,
    required int limit,
  });

  /// Plays a key-based scope (artist, playlist, smart playlist, favorites, album, album grid or
  /// explicit album selection). A null `sort` keeps the scope's natural order.
  Future<void> playScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
    int? start,
    bool? shuffle,
  });

  /// Inserts a key-based scope at the front of the "Play next" section.
  Future<void> playNextScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  });

  /// Appends a key-based scope to the end of the "Play next" section.
  Future<void> addScopeToQueue(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  });

  /// Play / pause, previous, next, shuffle, repeat, mute.
  Future<void> togglePlayPause();
  Future<void> next();
  Future<void> previous();
  Future<void> toggleShuffle();
  Future<void> cycleRepeat();
  Future<void> toggleMute();

  /// Seeks to an absolute position in seconds, and sets the linear volume (`0.0..=1.0`).
  Future<void> seek(double seconds);
  Future<void> setVolume(double volume);

  /// How often the engine emits position ticks.
  Future<void> setTickMode(TickMode mode);
}

/// Online lookups and mutations (GAP-B2/B3/B4): the lyric/cover pickers, artist pictures and
/// the Spotify / YouTube Music link import. Searches and the link preview are async reads the
/// picker awaits; the mutations are commands whose outcome arrives as an event plus a notice.
abstract interface class OnlineBridge {
  /// Searches the enabled lyrics providers for one track's metadata ("Search online" / lyric
  /// picker). An empty list means every provider answered and none matched.
  Future<List<OnlineLyricCandidate>> searchOnlineLyrics({
    required String title,
    String artist = '',
    String album = '',
    double? durationS,
  });

  /// Saves one chosen candidate's [OnlineLyricCandidate.text] for [trackId]: a sidecar `.lrc`
  /// beside the file (`LyricsSaveTarget.sidecar`, desktop) or the app-private lyrics cache
  /// (`LyricsSaveTarget.cache`, mobile).
  Future<void> applyLyrics({
    required String trackId,
    required String text,
    required LyricsSaveTarget target,
  });

  /// Reloads the current track's lyrics from disk/cache (`Lyrics::ReloadCurrent`);
  /// the result arrives as `Lyrics::Updated`.
  Future<void> reloadLyrics();

  /// Searches the enabled artwork providers for one album's covers (cover picker). An empty
  /// list means every provider answered and none matched.
  Future<List<OnlineCoverCandidate>> searchOnlineAlbumCovers({
    required String artist,
    required String album,
  });

  /// Sets the chosen online cover on one album (by its opaque album key); the first URL that
  /// downloads a sane image wins and the library reloads.
  Future<void> setAlbumCoverFromUrls({
    required String albumKey,
    required List<String> urls,
  });

  /// The picture currently resolved for one artist (custom before auto-fetched), or null when
  /// the artist has none. [artistKey] is canonicalized with the 1.0 key in the engine.
  Future<ArtistPicture?> artistPicture(String artistKey);

  /// Sets the user-customized artist picture from a local image file.
  Future<void> changeArtistPicture({
    required String artistKey,
    required String imagePath,
  });

  /// Removes the customized artist picture; the auto-fetched one takes over.
  Future<void> resetArtistPicture(String artistKey);

  /// Re-fetches one artist's picture online (its cached miss is forgotten first).
  Future<void> refreshArtistPicture({
    required String artistKey,
    String artistName = '',
  });

  /// Clears every auto-fetched artist picture and cached miss (the Settings action);
  /// customized pictures are preserved.
  Future<void> refreshAllArtistPictures();

  /// Fetches one public Spotify / YouTube Music playlist link and matches its tracks against
  /// the local library: the preview (name, matched and unmatched) shown before creating.
  Future<RemotePlaylistPreview> previewPlaylistLinkImport(String url);

  /// Creates the playlist a link-import preview matched, from its local track keys in order.
  Future<void> createPlaylistFromLinkImport({
    required String name,
    required List<String> trackIds,
  });

  /// Sets one album's cover from a local image file (the O5 cover picker's "Choose image").
  Future<void> setAlbumCoverFromFile({
    required String albumKey,
    required String imagePath,
  });

  /// Removes one album's cached cover so the file's own art takes over (cover picker "Reset").
  Future<void> resetAlbumCover(String albumKey);

  /// Starts the O6 lyrics batch over [targets] (folders or files) with the live provider
  /// switches; returns the job id its progress events carry.
  Future<int> startLyricsBatch({
    required List<String> targets,
    required LyricsSaveMode saveMode,
    required bool skipExisting,
  });

  /// Stops the running lyrics batch.
  Future<void> cancelLyricsBatch();
}

/// Thrown by a `pick*` controller helper when the platform has no file picker, so the
/// surface falls back to typing the path (the WP5.5 placeholder flow) instead of doing
/// nothing. A cancelled picker is not this exception: it returns an empty list / null.
final class PickerUnavailable implements Exception {
  const PickerUnavailable();
}

/// The native file pickers (WP5.8): Linux uses the XDG Desktop Portal dialogs from
/// `azurose-platform-linux`; cancelling returns an empty list / null, and a missing portal
/// (or a platform without a picker yet) throws the bridge's folder-picker-unavailable
/// error, which the settings controller turns into [PickerUnavailable].
abstract interface class PortalBridge {
  /// Opens the native music-file picker; an empty list means the user cancelled.
  Future<List<String>> pickMusicFiles();

  /// Opens the native import picker for a playlist / backup file; null means cancelled.
  Future<String?> pickPlaylistImportFile();

  /// Opens the native save dialog for a backup ZIP; null means cancelled.
  Future<String?> pickBackupExportFile(String suggestedName);

  /// Opens the native save dialog for a playlist export; [isZip] selects the ZIP filter (a
  /// custom-playlist ZIP) instead of M3U8. Null means cancelled. The returned path is already
  /// the portal-granted destination and must be passed to the engine unchanged.
  Future<String?> pickPlaylistExportFile(
    String suggestedName, {
    required bool isZip,
  });

  /// Opens the native listening-history import picker; an empty list means cancelled.
  Future<List<String>> pickListenHistoryFiles();

  /// Opens the native save dialog for a listening-history export; null means cancelled.
  Future<String?> pickListenExportFile(
    String suggestedName, {
    required bool csv,
  });

  /// Opens the native PEQ import picker; null means cancelled.
  Future<String?> pickPeqImportFile();

  /// Opens the native save dialog for a PEQ export; null means cancelled.
  Future<String?> pickPeqExportFile(String suggestedName);

  /// Opens the native image picker for a cover / artist picture (JPEG, PNG, WebP); null means
  /// cancelled (WP5.6 cover and artist-picture pickers).
  Future<String?> pickCoverImage();
}

/// The bridge surface the app depends on.
abstract interface class Bridge
    implements
        EngineBridge,
        LibraryBridge,
        PlayerBridge,
        OnlineBridge,
        PortalBridge,
        SettingsBridge,
        StatsBridge,
        YtmBridge {}
