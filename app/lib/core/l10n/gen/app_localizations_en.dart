// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get appTitle => 'Azurose';

  @override
  String get navLibrary => 'Library';

  @override
  String get navPlaylists => 'Playlists';

  @override
  String get navSearch => 'Search';

  @override
  String get navStats => 'Stats';

  @override
  String get navYtMusic => 'YT Music';

  @override
  String get navSettings => 'Settings';

  @override
  String get libraryAlbumsTab => 'Albums';

  @override
  String get libraryArtistsTab => 'Artists';

  @override
  String get libraryTracksTab => 'Tracks';

  @override
  String get libraryEmpty => 'Library is empty';

  @override
  String get libraryAddMusic => 'Add music';

  @override
  String get libraryLoadError => 'Can\'t read your library';

  @override
  String get libraryRetry => 'Try again';

  @override
  String albumTrackCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks',
      one: '1 track',
      zero: 'No tracks',
    );
    return '$_temp0';
  }

  @override
  String get playerNothingPlaying => 'Nothing playing';

  @override
  String get playerMiniPlayer => 'Mini player';

  @override
  String get playerMiniPlayerTooltip => 'Mini player (Ctrl+M)';

  @override
  String get playerMiniOpenMain => 'Open Azurose';

  @override
  String get playerMiniEmptyArtist => 'Azurose Mini';

  @override
  String get playerPlay => 'Play';

  @override
  String get playerPause => 'Pause';

  @override
  String get playerPlayTooltip => 'Play (Space)';

  @override
  String get playerPauseTooltip => 'Pause (Space)';

  @override
  String get playerPrevious => 'Previous';

  @override
  String get playerPreviousTooltip => 'Previous (Ctrl+←)';

  @override
  String get playerNext => 'Next';

  @override
  String get playerNextTooltip => 'Next (Ctrl+→)';

  @override
  String get playerSeek => 'Seek';

  @override
  String get playerTabPlaying => 'Playing';

  @override
  String get playerAudio => 'Audio';

  @override
  String playerArtistAlbum(String artist, String album) {
    return '$artist · $album';
  }

  @override
  String fullPlayerTitle(String album) {
    return 'Now playing · $album';
  }

  @override
  String get playerCloseFull => 'Close full player (Esc)';

  @override
  String get playerNothingPlayingBody =>
      'Play something from your library and it will show here.';

  @override
  String get playerPlaybackFailed => 'Can\'t play this file';

  @override
  String get playerSkipTrack => 'Skip';

  @override
  String playerSpecStream(String codec, String rate, int bitrate) {
    return '$codec · $rate kHz · $bitrate kbps';
  }

  @override
  String playerSpecLocalFull(String codec, String rate, int bits, int bitrate) {
    return '$codec · $rate kHz · $bits-bit · $bitrate kbps';
  }

  @override
  String playerSpecLocalNoBitrate(String codec, String rate, int bits) {
    return '$codec · $rate kHz · $bits-bit';
  }

  @override
  String playerSpecLocalLossy(String codec, String rate, int bitrate) {
    return '$codec · $rate kHz · $bitrate kbps';
  }

  @override
  String playerSpecLocalRateOnly(String codec, String rate) {
    return '$codec · $rate kHz';
  }

  @override
  String get playerCoverSwipeHint =>
      'Swipe sideways to change track, down to close';

  @override
  String get placeholderTitle => 'Coming soon';

  @override
  String get placeholderBody =>
      'This screen arrives with the P5 work packages.';

  @override
  String backTo(String parent) {
    return 'Back to $parent';
  }

  @override
  String get searchHint => 'Search your library';

  @override
  String get searchFilterAll => 'All';

  @override
  String get searchCompactHint => 'Search tracks, albums, artists';

  @override
  String searchGroupHeading(String name, int count) {
    return '$name ($count)';
  }

  @override
  String searchShowAll(int count) {
    return 'Show all $count';
  }

  @override
  String searchNothingMatches(String query) {
    return 'Nothing matches “$query”';
  }

  @override
  String get searchTryFewerWords => 'Try fewer words';

  @override
  String get searchFailed => 'Search failed';

  @override
  String searchTruncated(int count) {
    return 'Showing the first $count. Refine your search.';
  }

  @override
  String get searchRecentTitle => 'Recent searches';

  @override
  String get searchClearRecents => 'Clear recent searches';

  @override
  String get searchRemoveRecent => 'Remove recent search';

  @override
  String searchKeyboardHint(String play, String queue, String down) {
    return '$play the top hit · $queue adds it to the queue · $down moves into the results';
  }

  @override
  String get playerShuffle => 'Shuffle';

  @override
  String get playerRepeat => 'Repeat';

  @override
  String get playerVolume => 'Volume';

  @override
  String get playerMute => 'Mute';

  @override
  String get playerFull => 'Full player';

  @override
  String get paneUpNext => 'Up next';

  @override
  String get paneLyrics => 'Lyrics';

  @override
  String get dialogCancel => 'Cancel';

  @override
  String get queueNowPlaying => 'Now playing';

  @override
  String queuePlayNextHeading(int count) {
    return 'Play next · $count';
  }

  @override
  String queueNextFromHeading(String source, int cursor, int total) {
    return 'Next from $source · $cursor of $total';
  }

  @override
  String get queueNextUpHeading => 'Next up';

  @override
  String get queueClearShort => 'Clear';

  @override
  String get queueClearPlayNext => 'Clear play next';

  @override
  String get queueGoToCurrent => 'Go to current track';

  @override
  String get actionSaveQueueAsPlaylist => 'Save queue as playlist…';

  @override
  String get queueSaveAsPlaylist => 'Save as playlist';

  @override
  String get queueSaveDialogTitle => 'Save queue as playlist';

  @override
  String get queueSaveAction => 'Save';

  @override
  String get queuePlaylistNameLabel => 'Playlist name';

  @override
  String get queueEmptyTitle => 'Nothing in the queue';

  @override
  String get queueEndOfQueue => 'End of queue';

  @override
  String get queueEmptyAction => 'Play something from your library';

  @override
  String get queueLoadError => 'Can\'t load the queue';

  @override
  String queueSaveDefaultName(String date) {
    return 'Queue · $date';
  }

  @override
  String queueFooterTracks(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks',
      one: '1 track',
    );
    return '$_temp0';
  }

  @override
  String queueFooterSummary(int count, String duration) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks',
      one: '1 track',
    );
    return '$_temp0 · $duration';
  }

  @override
  String get lyricsLoadError => 'Can\'t read the lyrics file';

  @override
  String get queueShowMore => 'Show more';

  @override
  String queueSelectedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count selected',
      one: '1 selected',
    );
    return '$_temp0';
  }

  @override
  String get queueRemoveSelected => 'Remove';

  @override
  String get queueClearSelection => 'Clear selection';

  @override
  String get queueDragHandle => 'Drag to reorder';

  @override
  String get queueOpenMenu => 'Queue options';

  @override
  String get lyricsLoading => 'Loading lyrics';

  @override
  String get lyricsNoneTitle => 'No lyrics for this track';

  @override
  String get lyricsSearchOnline => 'Search online';

  @override
  String get lyricsReload => 'Reload';

  @override
  String get lyricsSynced => 'Synced';

  @override
  String get lyricsNotSynced => 'Not synced';

  @override
  String lyricsSourceLine(String source, String state) {
    return 'Source: $source · $state';
  }

  @override
  String get lyricsSearchNone => 'No lyrics found online';

  @override
  String get lyricsSearchUnreachable => 'Can\'t reach the lyrics providers';

  @override
  String get shortcutsSheet => 'Keyboard shortcuts';

  @override
  String get startupFailed => 'Azurose could not start';

  @override
  String get startupFailedHint =>
      'Restart the app. Details are in native-error.log in the app data folder.';

  @override
  String get albumEmpty => 'This album has no tracks';

  @override
  String get engineDisconnected => 'Lost the connection to the player engine';

  @override
  String get engineDisconnectedHint =>
      'Try again. If it keeps happening, restart Azurose; details are in native-error.log.';

  @override
  String albumCardSubtitle(String artist, int year) {
    return '$artist · $year';
  }

  @override
  String get trackPlaying => 'Playing';

  @override
  String get actionMoreOptions => 'More options';

  @override
  String get actionPlayNext => 'Play next';

  @override
  String get actionAddToQueue => 'Add to queue';

  @override
  String get actionAddToFavorites => 'Add to favorites';

  @override
  String get actionRemoveFromFavorites => 'Remove from favorites';

  @override
  String get actionAddToPlaylist => 'Add to playlist…';

  @override
  String get actionRemoveFromPlaylist => 'Remove from this playlist';

  @override
  String get actionRemoveFromQueue => 'Remove from queue';

  @override
  String get actionMoveUp => 'Move up';

  @override
  String get actionMoveDown => 'Move down';

  @override
  String get actionPlayNow => 'Play now';

  @override
  String get actionGoToAlbum => 'Go to album';

  @override
  String get actionGoToArtist => 'Go to artist';

  @override
  String get actionEditTags => 'Edit tags…';

  @override
  String get actionEditAlbumTags => 'Edit album tags…';

  @override
  String get actionRemoveFromLibrary => 'Remove from library…';

  @override
  String get actionOpen => 'Open';

  @override
  String get actionNewPlaylist => 'New playlist…';

  @override
  String get actionNewSmartPlaylist => 'New smart playlist…';

  @override
  String get actionRename => 'Rename';

  @override
  String get actionChangeCover => 'Change cover…';

  @override
  String get actionRemoveCover => 'Remove cover';

  @override
  String get actionEditRules => 'Edit rules…';

  @override
  String get actionExportM3U8 => 'Export as M3U8';

  @override
  String get actionExportZip => 'Export as ZIP';

  @override
  String get actionDeletePlaylist => 'Delete playlist';

  @override
  String get actionChangePicture => 'Change picture…';

  @override
  String get actionResetPicture => 'Reset picture';

  @override
  String get actionClearQueue => 'Clear queue';

  @override
  String get snackUndo => 'Undo';

  @override
  String snackAddedToQueue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks added to queue',
      one: 'Added to queue',
    );
    return '$_temp0';
  }

  @override
  String snackPlaysNext(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks play next',
      one: 'Plays next',
    );
    return '$_temp0';
  }

  @override
  String snackRemovedFromQueue(String title) {
    return 'Removed “$title” from the queue';
  }

  @override
  String get snackMovedInQueue => 'Moved in the queue';

  @override
  String get snackClearedQueue => 'Cleared the queue';

  @override
  String snackRemovedFromPlaylist(String name) {
    return 'Removed from “$name”';
  }

  @override
  String snackDeletedPlaylist(String name) {
    return 'Deleted “$name”';
  }

  @override
  String snackAddedToPlaylist(String name) {
    return 'Added to “$name”';
  }

  @override
  String snackSavedQueue(String name) {
    return 'Saved “$name”';
  }

  @override
  String get windowMinimize => 'Minimize';

  @override
  String get windowMaximize => 'Maximize';

  @override
  String get windowRestore => 'Restore';

  @override
  String get windowClose => 'Close';

  @override
  String get titleSearchTooltip => 'Search (Ctrl+F)';

  @override
  String get sidebarCollapse => 'Collapse sidebar';

  @override
  String get sidebarExpand => 'Expand sidebar';

  @override
  String get paneClose => 'Close pane';

  @override
  String get playerQueueTooltip => 'Up next (Q)';

  @override
  String get playerLyricsTooltip => 'Lyrics (L)';

  @override
  String get playerUnmute => 'Unmute';

  @override
  String get outputChipTooltip => 'Audio output';

  @override
  String outputBitPerfect(int bits, String rate) {
    return 'Bit-perfect · $bits/$rate';
  }

  @override
  String outputDirect(int bits, String rate) {
    return 'Direct · $bits/$rate';
  }

  @override
  String get outputBitPerfectPlain => 'Bit-perfect';

  @override
  String get outputDirectPlain => 'Direct';

  @override
  String get outputNotBitPerfect => 'Not bit-perfect';

  @override
  String get outputNotBitPerfectHint =>
      'Azurose changes the signal before it reaches the device.';

  @override
  String get outputShared => 'Shared output';

  @override
  String playerArtistBitPerfect(String artist) {
    return '$artist · Bit-perfect';
  }

  @override
  String playerArtistDirect(String artist) {
    return '$artist · Direct';
  }

  @override
  String get commonCancel => 'Cancel';

  @override
  String get settingsSearchHint => 'Search settings';

  @override
  String settingsSearchResultPrefix(String group, String title) {
    return '$group · $title';
  }

  @override
  String get settingsClearSearch => 'Clear search';

  @override
  String settingsSearchNoResults(String query) {
    return 'No settings match “$query”';
  }

  @override
  String get settingsSaveFailed => 'Couldn\'t save settings.';

  @override
  String get settingsLoadFailed => 'Can\'t read your settings';

  @override
  String get settingsLoadFailedHint =>
      'Try again. If it keeps happening, restart Azurose.';

  @override
  String get settingsGroupPlayback => 'Playback';

  @override
  String get settingsGroupPlaybackSummary => 'Crossfade, ReplayGain';

  @override
  String get settingsGroupAudioOutput => 'Audio output';

  @override
  String get settingsGroupAudioOutputSummary => 'Output device, bit-perfect';

  @override
  String get settingsGroupEqualizer => 'Equalizer';

  @override
  String get settingsGroupEqualizerSummary => 'Parametric EQ and profiles';

  @override
  String get settingsGroupLibrary => 'Library';

  @override
  String get settingsGroupLibrarySummary => 'Folders, scanning';

  @override
  String get settingsGroupAppearance => 'Appearance';

  @override
  String get settingsGroupAppearanceSummary => 'Theme, accent, animations';

  @override
  String get settingsGroupOnline => 'Online sources';

  @override
  String get settingsGroupOnlineSummary => 'Artwork, artist pictures, lyrics';

  @override
  String get settingsGroupIntegrations => 'Integrations';

  @override
  String get settingsGroupIntegrationsSummary => 'Tray, Discord';

  @override
  String get settingsGroupHistory => 'History and recaps';

  @override
  String get settingsGroupHistorySummary => 'Listening history, recaps';

  @override
  String get settingsGroupBackup => 'Backup and restore';

  @override
  String get settingsGroupBackupSummary => 'Backup, playlist import and export';

  @override
  String get settingsGroupAdvanced => 'Advanced';

  @override
  String get settingsGroupAdvancedSummary => 'Graphics, battery';

  @override
  String get settingsGroupAbout => 'About';

  @override
  String get settingsGroupAboutSummary => 'Version, licenses, shortcuts';

  @override
  String get settingsReplayGain => 'ReplayGain';

  @override
  String get settingsReplayGainDescription => 'Match loudness between tracks.';

  @override
  String get settingsReplayGainOff => 'Off';

  @override
  String get settingsReplayGainTrack => 'Track';

  @override
  String get settingsReplayGainAlbum => 'Album';

  @override
  String get settingsCrossfade => 'Crossfade';

  @override
  String get settingsCrossfadeDescription =>
      'Fade between tracks. Skipped inside an album.';

  @override
  String get settingsCrossfadeDirectHint => 'Not available with direct output.';

  @override
  String get settingsCrossfadeOff => 'Off';

  @override
  String get settingsPeqLoadFailed => 'Can\'t read the equalizer';

  @override
  String settingsCrossfadeValue(int seconds) {
    return '$seconds s';
  }

  @override
  String get settingsAutoReplayGain => 'Scan ReplayGain automatically';

  @override
  String get settingsAutoReplayGainDescription =>
      'Write ReplayGain tags when tracks are added or updated.';

  @override
  String get settingsScanReplayGainNow => 'Scan ReplayGain now';

  @override
  String get settingsScanReplayGainNowDescription =>
      'Measure the loudness of every track and write the tags.';

  @override
  String get settingsOutputDevice => 'Output device';

  @override
  String get settingsOutputDeviceDescription => 'Where sound is played.';

  @override
  String get settingsOutputSystemDefault => 'System default (shared)';

  @override
  String get settingsOutputBitPerfectTag => 'Bit-perfect';

  @override
  String get settingsRefreshDevices => 'Refresh';

  @override
  String get settingsDirectVolumeBridge => 'Volume keys with direct output';

  @override
  String get settingsDirectVolumeBridgeDescription =>
      'System volume keys control a direct ALSA device through a PipeWire bridge.';

  @override
  String get settingsDirectVolumeBridgeVirtualSink => 'PipeWire bridge';

  @override
  String get settingsDirectVolumeBridgeHardwareOnly => 'Hardware mixer only';

  @override
  String get settingsEqualizer => 'Equalizer';

  @override
  String get settingsEqualizerDescription => 'Adjust sound by frequency.';

  @override
  String get settingsPeqProfile => 'Profile';

  @override
  String get settingsPeqSaveAs => 'Save as…';

  @override
  String get settingsPeqProfileName => 'Profile name';

  @override
  String get settingsPeqImport => 'Import…';

  @override
  String get settingsPeqExport => 'Export…';

  @override
  String get settingsPeqReset => 'Reset';

  @override
  String get settingsPeqDelete => 'Delete';

  @override
  String get settingsPeqPreamp => 'Preamp';

  @override
  String get settingsPeqAutoPreamp => 'Auto preamp';

  @override
  String get settingsPeqAutoPreampDescription =>
      'Set the preamp from the strongest band boost.';

  @override
  String settingsPeqBand(int number) {
    return 'Band $number';
  }

  @override
  String get settingsPeqType => 'Type';

  @override
  String get settingsPeqFrequency => 'Frequency';

  @override
  String get settingsPeqGain => 'Gain';

  @override
  String get settingsPeqQ => 'Q';

  @override
  String get settingsPeqAddBand => 'Add band';

  @override
  String get settingsPeqRemoveBand => 'Remove band';

  @override
  String get settingsPeqEnableBand => 'Enable band';

  @override
  String get settingsPeqFilterPk => 'Peaking';

  @override
  String get settingsPeqFilterLsq => 'Low shelf';

  @override
  String get settingsPeqFilterHsq => 'High shelf';

  @override
  String get settingsPeqFilterLp => 'Low pass';

  @override
  String get settingsPeqFilterHp => 'High pass';

  @override
  String get settingsPeqGraphLabel => 'Equalizer response graph';

  @override
  String get settingsPeqDirectOutputNotice =>
      'Equalizer bypassed by bit-perfect output';

  @override
  String get settingsPeqDirectOutputHint =>
      'Direct output plays the signal unchanged, so equalizer edits have no effect. Your saved profile is kept.';

  @override
  String get settingsFilePath => 'File path';

  @override
  String get settingsLibraryFolders => 'Library folders';

  @override
  String get settingsAndroidMusicAccess => 'Music access';

  @override
  String get settingsAndroidMusicAccessDescription =>
      'Let Azurose read audio, cover art and send media notifications.';

  @override
  String get settingsAndroidMusicAccessAction => 'Allow access';

  @override
  String get settingsAndroidMusicAccessDenied =>
      'Music access was not granted.';

  @override
  String get settingsAndroidMusicRefreshFailed =>
      'Couldn\'t refresh the music library. Try again.';

  @override
  String get settingsLibraryFoldersDescription =>
      'Folders Azurose scans for music.';

  @override
  String get settingsIosDocumentsHint =>
      'Add music through the Files app (On My iPhone → Azurose), or choose a folder below.';

  @override
  String get settingsIosDocumentsFolder => 'Azurose folder in the Files app';

  @override
  String get settingsIosChooseFolder => 'Choose folder…';

  @override
  String get settingsIosCopyLog => 'Copy import log';

  @override
  String get settingsIosLogCopied => 'Import log copied.';

  @override
  String get settingsIosLogEmpty => 'No import log yet.';

  @override
  String get settingsIosFolderAccessLost =>
      'Access expired — choose this folder again to reconnect.';

  @override
  String get settingsIosReconnectFolder => 'Reconnect';

  @override
  String get settingsAddFolders => 'Add folders…';

  @override
  String get settingsAddFiles => 'Add files…';

  @override
  String get settingsRemoveFolder => 'Remove folder';

  @override
  String get settingsWatchFolders => 'Watch folders for changes';

  @override
  String get settingsWatchFoldersDescription =>
      'Scan again when files in these folders change.';

  @override
  String get settingsScanOnStartup => 'Scan on startup';

  @override
  String get settingsScanOnStartupDescription =>
      'Scan the library every time Azurose starts.';

  @override
  String get settingsRescanLibrary => 'Rescan library';

  @override
  String get settingsRescanLibraryDescription =>
      'Scan every library folder again.';

  @override
  String get settingsCancelScan => 'Cancel scan';

  @override
  String get settingsRemoveMissingTracks => 'Remove missing tracks…';

  @override
  String get settingsRemoveMissingTracksHint =>
      'Available after a scan finds missing tracks.';

  @override
  String get settingsTheme => 'Theme';

  @override
  String get settingsThemeDescription =>
      'Light or dark colors, or follow the system.';

  @override
  String get settingsThemeSystem => 'System';

  @override
  String get settingsThemeLight => 'Light';

  @override
  String get settingsThemeDark => 'Dark';

  @override
  String get settingsAccentFromCover => 'Use the cover\'s color';

  @override
  String get settingsAccentFromCoverDescription =>
      'Tint the app from the current album cover.';

  @override
  String get settingsAccentSource => 'Material color source';

  @override
  String get settingsAccentSourceDescription =>
      'Tint the app from the default palette, the playing cover, or your device wallpaper.';

  @override
  String get settingsAccentSourceDefault => 'Default';

  @override
  String get settingsAccentSourceCover => 'Cover';

  @override
  String get settingsAccentSourceWallpaper => 'Wallpaper';

  @override
  String get settingsAppScale => 'Interface scale';

  @override
  String get settingsAppScaleDescription =>
      'Scale the interface to fit your screen without breaking the layout.';

  @override
  String get settingsAppScaleReset => 'Reset';

  @override
  String get settingsEnableAnimations => 'Animations';

  @override
  String get settingsEnableAnimationsDescription =>
      'Also follows your system\'s reduce-motion setting.';

  @override
  String get settingsShowTitlebar => 'Show window buttons';

  @override
  String get settingsShowTitlebarDescription =>
      'Minimize, maximize and close buttons in the title bar.';

  @override
  String get settingsLanguage => 'Language';

  @override
  String get settingsLanguageDescription =>
      'The language of the app. System follows your desktop.';

  @override
  String get settingsLanguageSystem => 'System';

  @override
  String get settingsLanguageEnglish => 'English';

  @override
  String get settingsLanguageVietnamese => 'Tiếng Việt';

  @override
  String get settingsArtworkProviders => 'Album artwork';

  @override
  String get settingsArtworkProvidersDescription =>
      'Azurose can fetch missing album covers from these services.';

  @override
  String get settingsArtworkItunes => 'iTunes';

  @override
  String get settingsArtworkDeezer => 'Deezer';

  @override
  String get settingsArtworkMusicbrainz => 'MusicBrainz';

  @override
  String get settingsArtworkDiscogs => 'Discogs';

  @override
  String get settingsResyncCovers => 'Resync covers';

  @override
  String get settingsResyncCoversDescription =>
      'Drop cached covers and extract them again from the files.';

  @override
  String get settingsArtistPictures => 'Artist pictures';

  @override
  String get settingsArtistPicturesDescription =>
      'Azurose can fetch artist photos from these services.';

  @override
  String get settingsArtistDeezer => 'Deezer';

  @override
  String get settingsArtistNetease => 'NetEase';

  @override
  String get settingsArtistTheaudiodb => 'TheAudioDB';

  @override
  String get settingsArtistFanart => 'fanart.tv';

  @override
  String get settingsArtistDiscogs => 'Discogs';

  @override
  String get settingsRefreshArtistPictures => 'Refresh artist pictures';

  @override
  String get settingsRefreshArtistPicturesDescription =>
      'Forget fetched artist photos and look them up again. Your own pictures stay.';

  @override
  String get settingsLyricsProviders => 'Lyrics';

  @override
  String get settingsLyricsProvidersDescription =>
      'Azurose can fetch lyrics from these services.';

  @override
  String get settingsLyricsLrclib => 'LRCLIB';

  @override
  String get settingsLyricsNetease => 'NetEase';

  @override
  String get settingsLyricsKugou => 'Kugou';

  @override
  String get settingsLyricsOvh => 'Lyrics.ovh';

  @override
  String get settingsApiKeys => 'API keys';

  @override
  String get settingsApiKeysDescription =>
      'Your own keys are optional where a built-in key exists.';

  @override
  String get settingsDiscogsToken => 'Discogs token';

  @override
  String get settingsTheaudiodbKey => 'TheAudioDB key';

  @override
  String get settingsFanartKey => 'fanart.tv key';

  @override
  String get settingsKeyUsingYours => 'Using your key';

  @override
  String get settingsKeyUsingBuiltin => 'Using the built-in key';

  @override
  String get settingsKeyNeedsKey => 'Needs a key';

  @override
  String get settingsEnableTray => 'Show a tray icon';

  @override
  String get settingsEnableTrayDescription =>
      'Keep Azurose one click away in the system tray.';

  @override
  String get settingsMinimizeToTray => 'When closing the window';

  @override
  String get settingsMinimizeToTrayDescription =>
      'What happens when you close the window.';

  @override
  String get settingsCloseAsk => 'Ask';

  @override
  String get settingsCloseMinimizeToTray => 'Minimize to tray';

  @override
  String get settingsCloseQuit => 'Quit';

  @override
  String get closePromptTitle => 'Background play';

  @override
  String get closePromptBody =>
      'Keep music playing in the background? If you choose Minimize, the player will stay active in your system tray when closed. You can toggle this setting anytime from the tray icon right-click menu.';

  @override
  String get closePromptRemember => 'Remember my choice';

  @override
  String get closePromptMinimize => 'Minimize';

  @override
  String get closePromptQuit => 'Quit';

  @override
  String get settingsPickerFailed => 'Couldn\'t open the file picker.';

  @override
  String get settingsEnableDiscordRpc => 'Show what I\'m playing on Discord';

  @override
  String get settingsEnableDiscordRpcDescription =>
      'Share the current track with Discord.';

  @override
  String get settingsDiscordConnected => 'Connected to Discord.';

  @override
  String get settingsDiscordWaiting => 'Waiting for Discord.';

  @override
  String get settingsDiscordRejected => 'Discord rejected the connection.';

  @override
  String get settingsDiscordFetchArtwork => 'Show album covers on Discord';

  @override
  String get settingsDiscordFetchArtworkDescription =>
      'Uses the artwork providers in Online sources.';

  @override
  String get settingsListeningStats => 'Keep listening history';

  @override
  String get settingsListeningStatsDescription =>
      'Record what you listen to for stats and recaps.';

  @override
  String get settingsRecapPopups => 'Show monthly and yearly recaps';

  @override
  String get settingsRecapPopupsDescription => 'Show a recap when one is due.';

  @override
  String get settingsRecapPopupsDisabledHint =>
      'Turn on listening history first.';

  @override
  String get settingsImportHistory => 'Import history…';

  @override
  String get settingsImportHistoryDescription =>
      'Merge listening history from a JSONL or CSV file.';

  @override
  String get settingsExportHistory => 'Export history…';

  @override
  String get settingsExportHistoryDescription =>
      'Save your listening history to a file.';

  @override
  String get settingsClearHistory => 'Clear history…';

  @override
  String get settingsClearHistoryDescription => 'Delete all recorded listens.';

  @override
  String get settingsClearHistoryTitle => 'Clear listening history?';

  @override
  String settingsClearHistoryBody(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'This deletes all $count recorded listens. Export first if you want a copy.',
      one: 'This deletes your 1 recorded listen. Export first if you want a copy.',
      zero:
          'This deletes all recorded listens. Export first if you want a copy.',
    );
    return '$_temp0';
  }

  @override
  String settingsOutputBitPerfectDevice(String label) {
    return '$label · Bit-perfect';
  }

  @override
  String settingsPeqDecibels(String value) {
    return '$value dB';
  }

  @override
  String settingsPeqHertz(String value) {
    return '$value Hz';
  }

  @override
  String get settingsDeleteHistory => 'Delete history';

  @override
  String get settingsHistoryFormat => 'Format';

  @override
  String get settingsHistoryFormatJsonl => 'JSON Lines (.jsonl)';

  @override
  String get settingsHistoryFormatCsv => 'CSV (.csv)';

  @override
  String get settingsExportBackup => 'Export backup…';

  @override
  String get settingsExportBackupDescription =>
      'Save playlists, favorites, settings and listening history to one file.';

  @override
  String get settingsImportBackup => 'Import backup or playlist…';

  @override
  String get settingsImportBackupDescription =>
      'Add a backup ZIP or a playlist file (M3U8).';

  @override
  String get settingsImportUnsupportedFile =>
      'Azurose can\'t import that file.';

  @override
  String get settingsGpuPreference => 'Graphics processor';

  @override
  String get settingsGpuIntegrated => 'Integrated GPU';

  @override
  String get settingsGpuDiscrete => 'Discrete GPU';

  @override
  String get settingsAppliesAfterRestart => 'Applies after restart.';

  @override
  String get settingsDisplayBackend => 'Display backend';

  @override
  String get settingsDisplayAuto => 'Automatic';

  @override
  String get settingsDisplayWayland => 'Wayland';

  @override
  String get settingsDisplayX11 => 'X11';

  @override
  String settingsAboutVersion(String version) {
    return 'Version $version';
  }

  @override
  String get settingsAboutLicense => 'License';

  @override
  String get settingsAboutLicenseValue => 'EUPL-1.2';

  @override
  String get settingsOpenSourceLicenses => 'Open source licenses';

  @override
  String get settingsOpenSourceLicensesDescription =>
      'Licenses of the software Azurose uses.';

  @override
  String get settingsProject => 'Project';

  @override
  String get settingsProjectUrl => 'github.com/Okarin2507/azurose';

  @override
  String get settingsKeyboardShortcuts => 'Keyboard shortcuts';

  @override
  String get settingsKeyboardShortcutsDescription =>
      'Keys for playing, navigating and editing.';

  @override
  String get settingsShortcutsGlobal => 'Global';

  @override
  String get settingsShortcutsPlayback => 'Playback';

  @override
  String get settingsShortcutsLists => 'Lists and search';

  @override
  String get settingsShortcutPlayPause => 'Play or pause';

  @override
  String get settingsShortcutPreviousTrack => 'Previous track';

  @override
  String get settingsShortcutNextTrack => 'Next track';

  @override
  String get settingsShortcutSeekBack => 'Seek back 10 seconds';

  @override
  String get settingsShortcutSeekForward => 'Seek forward 10 seconds';

  @override
  String get settingsShortcutVolumeUp => 'Volume up';

  @override
  String get settingsShortcutVolumeDown => 'Volume down';

  @override
  String get settingsShortcutVolumeUpDown => 'Volume up / down';

  @override
  String get settingsShortcutFocusRegions => 'Move focus between regions';

  @override
  String get settingsShortcutMute => 'Mute';

  @override
  String get settingsShortcutShuffle => 'Shuffle';

  @override
  String get settingsShortcutRepeat => 'Repeat';

  @override
  String get settingsShortcutFocusSearch => 'Focus search';

  @override
  String get settingsShortcutGoLibrary => 'Go to Library';

  @override
  String get settingsShortcutGoPlaylists => 'Go to Playlists';

  @override
  String get settingsShortcutGoSearch => 'Go to Search';

  @override
  String get settingsShortcutGoStats => 'Go to Stats';

  @override
  String get settingsShortcutGoSettings => 'Go to Settings';

  @override
  String settingsShortcutLibraryTabs(
    String albums,
    String artists,
    String tracks,
  ) {
    return 'Library tab: $albums, $artists, $tracks';
  }

  @override
  String get settingsShortcutLibraryAlbums => 'Library tab: Albums';

  @override
  String get settingsShortcutLibraryArtists => 'Library tab: Artists';

  @override
  String get settingsShortcutLibraryTracks => 'Library tab: Tracks';

  @override
  String get settingsShortcutToggleQueuePane => 'Toggle the Up next pane';

  @override
  String get settingsShortcutToggleLyricsPane => 'Toggle the lyrics pane';

  @override
  String get settingsShortcutToggleFullPlayer => 'Toggle the full player';

  @override
  String get settingsShortcutToggleMiniPlayer => 'Toggle the mini player';

  @override
  String get settingsShortcutRescanLibrary => 'Rescan the library';

  @override
  String get settingsShortcutShortcutsSheet => 'Show keyboard shortcuts';

  @override
  String get settingsShortcutQuit => 'Quit';

  @override
  String get settingsShortcutBack => 'Back';

  @override
  String get settingsShortcutUndo => 'Undo the last edit';

  @override
  String get settingsShortcutCloseLayer => 'Close the top layer';

  @override
  String get settingsShortcutPlayItem => 'Play the focused item';

  @override
  String get settingsShortcutAddToQueue => 'Add to queue';

  @override
  String get settingsShortcutPlayNext => 'Play next';

  @override
  String get settingsShortcutOpenItem => 'Open the focused item';

  @override
  String get settingsShortcutAddToFavorites =>
      'Add to or remove from favorites';

  @override
  String get settingsShortcutAddToPlaylist => 'Add to playlist';

  @override
  String get settingsShortcutEditTags => 'Edit tags';

  @override
  String get settingsShortcutRemoveItem => 'Remove the focused item';

  @override
  String get settingsShortcutRemoveFromLibrary => 'Remove from the library';

  @override
  String get settingsShortcutSelectAll => 'Select all shown';

  @override
  String get settingsShortcutContextMenu => 'Open the context menu';

  @override
  String settingsShortcutMoveItemUpDown(String up, String down) {
    return '$up / $down';
  }

  @override
  String get settingsShortcutMoveItemUp => 'Move the focused item up';

  @override
  String get settingsShortcutMoveItemDown => 'Move the focused item down';

  @override
  String get settingsShortcutRenamePlaylist => 'Rename the playlist';

  @override
  String get libraryFilterAlbumsHint => 'Filter albums';

  @override
  String get libraryFilterArtistsHint => 'Filter artists';

  @override
  String get libraryFilterTracksHint => 'Filter tracks';

  @override
  String get libraryClearFilter => 'Clear filter';

  @override
  String get libraryFiltered => 'Filtered';

  @override
  String get librarySortAlbums => 'Sort albums';

  @override
  String get libraryFiltersSortTooltip => 'Filters and sorting';

  @override
  String get libraryClearFilters => 'Clear filters';

  @override
  String get libraryNoAlbumsMatch => 'No albums match these filters';

  @override
  String get libraryNoArtistsMatch => 'No artists match these filters';

  @override
  String get libraryNoTracksMatch => 'No tracks match these filters';

  @override
  String get libraryRescan => 'Rescan library';

  @override
  String get libraryCancelScan => 'Cancel scan';

  @override
  String scanScanning(String phase, int scanned, int total) {
    String _temp0 = intl.Intl.selectLogic(phase, {
      'discovering': 'Finding files',
      'scanning': 'Reading tags',
      'covers': 'Finding covers',
      'replaygain': 'Measuring ReplayGain',
      'other': 'Scanning files',
    });
    return '$_temp0 · $scanned of $total';
  }

  @override
  String scanUpToDate(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks',
      one: '1 track',
    );
    return 'Library up to date · $_temp0';
  }

  @override
  String get scanCancelled => 'Scan cancelled';

  @override
  String get libraryFilterFavorites => 'Favorites';

  @override
  String get libraryFilterHiRes => 'Hi-res';

  @override
  String get libraryFilterLossless => 'Lossless';

  @override
  String get libraryFilterDsd => 'DSD';

  @override
  String get libraryFilterRecentlyAdded => 'Recently added';

  @override
  String get librarySortDateAdded => 'Date added';

  @override
  String get librarySortName => 'Name';

  @override
  String get librarySortArtist => 'Artist';

  @override
  String get librarySortYear => 'Year';

  @override
  String get librarySortLastPlayed => 'Last played';

  @override
  String get librarySortPlayCount => 'Play count';

  @override
  String get librarySortAscending => 'Sort ascending';

  @override
  String get librarySortDescending => 'Sort descending';

  @override
  String get librarySortOrderOldest => 'Oldest';

  @override
  String get librarySortOrderNewest => 'Newest';

  @override
  String get librarySortOrderFewest => 'Fewest';

  @override
  String get librarySortOrderMost => 'Most';

  @override
  String get librarySortOrderAZ => 'A–Z';

  @override
  String get librarySortOrderZA => 'Z–A';

  @override
  String get libraryViewGrid => 'Grid';

  @override
  String get libraryViewList => 'List';

  @override
  String get libraryNothingToPlay => 'Nothing to play';

  @override
  String libraryPlayAlbumsShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Play the $count albums shown',
      one: 'Play the 1 album shown',
    );
    return '$_temp0';
  }

  @override
  String libraryShuffleAlbumsShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Shuffle the $count albums shown',
      one: 'Shuffle the 1 album shown',
    );
    return '$_temp0';
  }

  @override
  String libraryPlayTracksShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Play the $count tracks shown',
      one: 'Play the 1 track shown',
    );
    return '$_temp0';
  }

  @override
  String libraryShuffleTracksShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Shuffle the $count tracks shown',
      one: 'Shuffle the 1 track shown',
    );
    return '$_temp0';
  }

  @override
  String librarySelectedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count selected',
      one: '1 selected',
    );
    return '$_temp0';
  }

  @override
  String get libraryClearSelection => 'Clear selection';

  @override
  String albumDisc(int number) {
    return 'Disc $number';
  }

  @override
  String artistAlbumCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count albums',
      one: '1 album',
    );
    return '$_temp0';
  }

  @override
  String get artistMostPlayed => 'Most played';

  @override
  String get artistShowAll => 'Show all';

  @override
  String get artistShowLess => 'Show less';

  @override
  String get artistNotFound => 'This artist is not in your library any more';

  @override
  String get artistNoAlbums => 'No albums';

  @override
  String get actionRefreshPicture => 'Refresh picture';

  @override
  String get actionScanReplayGain => 'Scan ReplayGain';

  @override
  String get onboardingTitle => 'Add your music';

  @override
  String get onboardingAndroidTitle => 'Allow access to your music';

  @override
  String get onboardingAndroidBody =>
      'Azurose reads the music on this device and keeps your library up to date.';

  @override
  String get onboardingAndroidAllow => 'Allow access';

  @override
  String get onboardingAndroidDeniedBody =>
      'Azurose can\'t read your music without permission. Try again or allow it in Android settings.';

  @override
  String get onboardingAndroidRefreshFailedBody =>
      'Azurose couldn\'t refresh your music library. Try again.';

  @override
  String get onboardingIosTitle => 'Add your music';

  @override
  String get onboardingIosBody =>
      'Choose a folder, add single files, or put them in the Azurose folder in the Files app. Supported formats: FLAC, ALAC, AAC, MP3, WAV and AIFF.';

  @override
  String get onboardingIosChooseFolder => 'Choose folder…';

  @override
  String get iosUnsupportedFormatLabel => 'Not supported on iOS';

  @override
  String get onboardingBody =>
      'Azurose reads the folders you choose and keeps them up to date.';

  @override
  String get onboardingChooseFolders => 'Choose folders';

  @override
  String get onboardingSkip => 'Skip for now';

  @override
  String get onboardingPickFailedBody =>
      'Azurose couldn\'t open the folder picker. Try again.';

  @override
  String get onboardingPickerUnavailableBody =>
      'The system folder picker isn\'t available here. Skip for now — you can add music later.';

  @override
  String get libraryEmptyScanning => 'Scanning';

  @override
  String get libraryEmptyScanningBody =>
      'Your music appears here as the scan finds it.';

  @override
  String get libraryLoadErrorBody =>
      'Try again. Restart Azurose if this keeps happening.';

  @override
  String get commonCopyDetails => 'Copy details';

  @override
  String get commonDismiss => 'Dismiss';

  @override
  String get restoredTitle => 'Library restored from a backup';

  @override
  String get restoredBody =>
      'Your library file was damaged, so Azurose restored the last good copy. Rescan to pick up recent changes.';

  @override
  String get restoredRescan => 'Rescan';

  @override
  String get libraryAddMusicFailed =>
      'Azurose couldn\'t open the folder picker. Try again.';

  @override
  String get libraryAddFilesFailed =>
      'Azurose couldn\'t add those files. Try again.';

  @override
  String get libraryAddMusicUnavailable =>
      'The system folder picker isn\'t available here.';

  @override
  String get statsRangeWeek => 'Week';

  @override
  String get statsRange4Weeks => '4 weeks';

  @override
  String get statsRange6Months => '6 months';

  @override
  String get statsRangeLifetime => 'Lifetime';

  @override
  String get statsPickMonthOrYear => 'Pick month or year…';

  @override
  String get statsPickTitle => 'Pick month or year';

  @override
  String get statsMonthLabel => 'Month';

  @override
  String get statsYearLabel => 'Year';

  @override
  String get statsPreviousMonth => 'Previous month';

  @override
  String get statsNextMonth => 'Next month';

  @override
  String get statsPreviousYear => 'Previous year';

  @override
  String get statsNextYear => 'Next year';

  @override
  String get statsShow => 'Show';

  @override
  String get statsTabOverview => 'Overview';

  @override
  String get statsTabTracks => 'Tracks';

  @override
  String get statsTabArtists => 'Artists';

  @override
  String get statsTabAlbums => 'Albums';

  @override
  String get statsTabHistory => 'History';

  @override
  String get statsOpenRecap => 'Open recap';

  @override
  String statsDueRecapTitle(String period) {
    return '$period recap';
  }

  @override
  String get statsKpiListenTime => 'Listening time';

  @override
  String get statsKpiPlays => 'Plays';

  @override
  String get statsKpiTracks => 'Tracks';

  @override
  String get statsKpiArtists => 'Artists';

  @override
  String get statsKpiAlbums => 'Albums';

  @override
  String get statsKpiActiveDays => 'Active days';

  @override
  String statsKpiBestStreak(int count) {
    return '$count-day best streak';
  }

  @override
  String statsDeltaVsPrevious(String change) {
    return '$change vs previous period';
  }

  @override
  String get statsActivity => 'Activity';

  @override
  String get statsActivityPerDay => 'Listening time per day';

  @override
  String get statsActivityPerMonth => 'Listening time per month';

  @override
  String get statsActivityPerYear => 'Listening time per year';

  @override
  String get statsWhenYouListen => 'When you listen';

  @override
  String get statsWeekdays => 'Weekdays';

  @override
  String get statsTopArtists => 'Top artists';

  @override
  String get statsTopTracks => 'Top tracks';

  @override
  String get statsTopAlbums => 'Top albums';

  @override
  String get statsSeeAll => 'See all';

  @override
  String statsPlaysLine(int plays, String time) {
    String _temp0 = intl.Intl.pluralLogic(
      plays,
      locale: localeName,
      other: '$plays plays',
      one: '1 play',
    );
    return '$_temp0 · $time';
  }

  @override
  String get statsListenerType => 'Listener type';

  @override
  String statsBusiestDay(String date, String time) {
    return 'Busiest day: $date · $time';
  }

  @override
  String statsNewArtists(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count new artists discovered',
      one: '1 new artist discovered',
    );
    return '$_temp0';
  }

  @override
  String get statsSources => 'Sources';

  @override
  String statsSourceLine(String source, String count, int pct) {
    return '$source · $count ($pct%)';
  }

  @override
  String get statsSourcesLabel => 'Where your listens come from';

  @override
  String get statsPersonaNightOwl => 'Night owl';

  @override
  String get statsPersonaNightOwlDescription =>
      'Most of your music plays after dark.';

  @override
  String get statsPersonaEarlyBird => 'Early bird';

  @override
  String get statsPersonaEarlyBirdDescription =>
      'You start the day with music already playing.';

  @override
  String get statsPersonaLoyalist => 'The loyalist';

  @override
  String get statsPersonaLoyalistDescription =>
      'You know what you love and you keep coming back to it.';

  @override
  String get statsPersonaExplorer => 'The explorer';

  @override
  String get statsPersonaExplorerDescription =>
      'Always digging for something you haven\'t heard.';

  @override
  String get statsPersonaMarathoner => 'The marathoner';

  @override
  String get statsPersonaMarathonerDescription =>
      'Long sessions, barely a pause.';

  @override
  String get statsPersonaEclectic => 'The eclectic';

  @override
  String get statsPersonaEclecticDescription =>
      'No single sound holds you for long.';

  @override
  String get statsSourceLocal => 'Azurose';

  @override
  String get statsSourceSpotify => 'Spotify';

  @override
  String get statsSourceAppleMusic => 'Apple Music';

  @override
  String get statsSourceLastFm => 'Last.fm';

  @override
  String get statsSourceListenBrainz => 'ListenBrainz';

  @override
  String get statsSourceYouTubeMusic => 'YouTube Music';

  @override
  String get statsCalculating => 'Calculating…';

  @override
  String get statsNoListensTitle => 'No listens yet';

  @override
  String get statsNoListensBody =>
      'A listen counts when you play at least half of a track or four minutes of it. Plays in Azurose are recorded here automatically, or import your history from another service.';

  @override
  String get statsNoListensPeriodTitle => 'Nothing here';

  @override
  String get statsNoListensPeriodBody =>
      'No listens in this period. Pick another period above.';

  @override
  String get statsHistoryOffTitle => 'Listening history is off';

  @override
  String get statsHistoryOffBody =>
      'Turn it on to see your stats. New plays are not recorded while it is off; existing history stays.';

  @override
  String get statsTurnOnHistory => 'Turn on listening history';

  @override
  String get statsErrorTitle => 'Can\'t read your history';

  @override
  String get statsErrorBody =>
      'Your listening history could not be read. Try again.';

  @override
  String statsImporting(String file) {
    return 'Importing $file…';
  }

  @override
  String get statsRecentListens => 'Recent listens';

  @override
  String get statsNoRecentListens => 'No listens yet.';

  @override
  String get statsImportedListens => 'Imported listens';

  @override
  String get statsClearSourceAction => 'Remove';

  @override
  String get statsClearSourceTitle => 'Remove imported listens?';

  @override
  String statsClearSourceBody(int count, String source) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'all $count listens',
      one: 'your 1 listen',
    );
    return 'This deletes $_temp0 imported from $source. Export first if you want a copy.';
  }

  @override
  String statsClearSourceBodyAll(String source) {
    return 'This deletes all listens imported from $source across your whole history. Export first if you want a copy.';
  }

  @override
  String get statsLastImport => 'Last import';

  @override
  String get statsImportFileUnknownFormat => 'unknown format';

  @override
  String statsImportFileLine(
    String name,
    String format,
    int listens,
    int skipped,
  ) {
    String _temp0 = intl.Intl.pluralLogic(
      listens,
      locale: localeName,
      other: '$listens listens',
      one: '1 listen',
    );
    return '$name · $format · $_temp0 · $skipped skipped';
  }

  @override
  String statsImportSummary(int added, int duplicates, int matched) {
    String _temp0 = intl.Intl.pluralLogic(
      added,
      locale: localeName,
      other: '$added added',
      one: '1 added',
    );
    String _temp1 = intl.Intl.pluralLogic(
      duplicates,
      locale: localeName,
      other: '$duplicates duplicates',
      one: '1 duplicate',
    );
    return '$_temp0 · $_temp1 · $matched linked to library tracks';
  }

  @override
  String get statsJustNow => 'just now';

  @override
  String statsMinutesAgo(int minutes) {
    return '$minutes min ago';
  }

  @override
  String statsHoursAgo(int hours) {
    return '$hours h ago';
  }

  @override
  String statsDaysAgo(int days) {
    return '$days d ago';
  }

  @override
  String get statsWeekdayMon => 'Mon';

  @override
  String get statsWeekdayTue => 'Tue';

  @override
  String get statsWeekdayWed => 'Wed';

  @override
  String get statsWeekdayThu => 'Thu';

  @override
  String get statsWeekdayFri => 'Fri';

  @override
  String get statsWeekdaySat => 'Sat';

  @override
  String get statsWeekdaySun => 'Sun';

  @override
  String statsActivityChartLabel(String unit, String peak) {
    return 'Activity chart: listening time per $unit. Busiest: $peak.';
  }

  @override
  String statsClockChartLabel(String hour, String time) {
    return 'Listening clock chart: busiest hour $hour, $time.';
  }

  @override
  String statsWeekdaysChartLabel(String day, String time) {
    return 'Weekdays chart: busiest day $day, $time.';
  }

  @override
  String get statsRecapPreparing => 'Preparing your recap';

  @override
  String get statsRecapEmptyTitle => 'Not enough listening yet';

  @override
  String get statsRecapEmptyBody => 'Play some music and your recap fills in.';

  @override
  String get statsRecapErrorTitle => 'Couldn\'t build the recap';

  @override
  String get statsRecapErrorBody =>
      'Your recap could not be prepared. Try again.';

  @override
  String statsRecapProgressLabel(int current, int total) {
    return 'Recap slide $current of $total';
  }

  @override
  String get statsRecapPreviousSlide => 'Previous slide';

  @override
  String get statsRecapNextSlide => 'Next slide';

  @override
  String get statsRecapCloseTooltip => 'Close recap';

  @override
  String statsRecapYourRecap(String period) {
    return 'Your $period recap';
  }

  @override
  String statsRecapIntroBody(int plays, int artists, String period) {
    String _temp0 = intl.Intl.pluralLogic(
      plays,
      locale: localeName,
      other: '$plays plays',
      one: '1 play',
    );
    String _temp1 = intl.Intl.pluralLogic(
      artists,
      locale: localeName,
      other: '$artists artists',
      one: '1 artist',
    );
    return '$_temp0 across $_temp1. Here is how your $period sounded.';
  }

  @override
  String get statsRecapTapHint =>
      'Tap right to continue, left to go back. Esc closes.';

  @override
  String get statsRecapMinutesLabel => 'Minutes listened';

  @override
  String statsRecapDaysOfMusic(String days) {
    return 'that\'s $days days of music';
  }

  @override
  String statsRecapHoursOfMusic(String hours) {
    return 'that\'s $hours hours of music';
  }

  @override
  String statsRecapDifferentTracks(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count different tracks',
      one: '1 different track',
    );
    return '$_temp0';
  }

  @override
  String get statsRecapFirstListenKicker => 'First listen';

  @override
  String get statsRecapTopArtistKicker => 'Your most played artist';

  @override
  String get statsRecapTopTrackKicker => 'Your most played track';

  @override
  String get statsRecapTopAlbumsKicker => 'Top albums';

  @override
  String get statsRecapMonthByMonthKicker => 'Month by month';

  @override
  String statsRecapBiggestMonth(String name) {
    return '$name was your biggest month';
  }

  @override
  String get statsRecapClockKicker => 'Listening clock';

  @override
  String statsRecapClockBody(String hour) {
    return 'You listen most around $hour:00';
  }

  @override
  String get statsRecapHabitsKicker => 'How you listened';

  @override
  String statsHabitBusiestDay(String time) {
    return 'busiest day · $time';
  }

  @override
  String get statsHabitLongestStreak => 'longest streak in a row';

  @override
  String get statsHabitDaysWithMusic => 'days with music';

  @override
  String get statsHabitNewArtists => 'new artists discovered';

  @override
  String statsRecapInReview(String period) {
    return '$period in review';
  }

  @override
  String get statsRecapOpenStats => 'Open stats';

  @override
  String get statsRecapDone => 'Done';

  @override
  String get statsDismissRecapCard => 'Dismiss recap';

  @override
  String get statsTurnOnFailed =>
      'Couldn\'t turn on listening history. Try again.';

  @override
  String get statsActionFailed => 'That didn\'t work. Try again.';

  @override
  String get statsUnitDay => 'day';

  @override
  String get statsUnitMonth => 'month';

  @override
  String get statsUnitYear => 'year';

  @override
  String get statsPeriodThisWeek => 'This week';

  @override
  String get statsPeriodLast4Weeks => 'Last 4 weeks';

  @override
  String get statsPeriodLast6Months => 'Last 6 months';

  @override
  String statsDurationHours(String hours) {
    return '$hours h';
  }

  @override
  String statsDurationMinutes(String minutes) {
    return '$minutes min';
  }

  @override
  String get commonSave => 'Save';

  @override
  String get commonCreate => 'Create';

  @override
  String get commonKeep => 'Keep';

  @override
  String get commonRemove => 'Remove';

  @override
  String get commonDiscard => 'Discard';

  @override
  String get commonClose => 'Close';

  @override
  String get commonReset => 'Reset';

  @override
  String get commonChooseImage => 'Choose image…';

  @override
  String get commonSearchOnline => 'Search online';

  @override
  String get commonAdded => 'Added';

  @override
  String get commonRemoved => 'Removed';

  @override
  String get commonNoMatches => 'No matches';

  @override
  String get commonSaveFailed => 'Something went wrong. Try again.';

  @override
  String missingTracksBanner(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks are missing from your folders',
      one: '1 track is missing from your folders',
    );
    return '$_temp0';
  }

  @override
  String get missingTracksReview => 'Review';

  @override
  String get missingTracksDialogTitle => 'Remove missing tracks?';

  @override
  String get missingTracksDialogBody =>
      'Azurose can\'t find these files any more. Removing them also removes them from playlists. Your other files are not touched.';

  @override
  String get missingTracksRoots => 'Searched these folders:';

  @override
  String get missingTracksKept => 'Missing tracks kept';

  @override
  String get coverPickerTitle => 'Change cover';

  @override
  String get coverPickerArtist => 'Artist';

  @override
  String get coverPickerAlbum => 'Album';

  @override
  String get coverPickerSearch =>
      'Search the enabled services for this album\'s cover';

  @override
  String get coverPickerSearching => 'Searching…';

  @override
  String coverPickerFound(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count covers found',
      one: '1 cover found',
      zero: 'No covers found',
    );
    return '$_temp0';
  }

  @override
  String get coverPickerChooseFile => 'Choose image…';

  @override
  String get coverPickerReset => 'Reset cover';

  @override
  String get coverPickerResetDescription =>
      'Removes the cached cover so the file\'s own art is used again.';

  @override
  String get coverPickerApplyFailed => 'Could not set the cover.';

  @override
  String get lyricPickerTitle => 'Choose lyrics';

  @override
  String get lyricPickerNoResults => 'No lyrics found for this track.';

  @override
  String get lyricPickerSynced => 'Synced';

  @override
  String get lyricPickerPlain => 'Plain text';

  @override
  String get lyricPickerInstrumental => 'Instrumental';

  @override
  String get lyricPickerApply => 'Use these lyrics';

  @override
  String get lyricPickerApplied => 'Lyrics saved';

  @override
  String get lyricPickerFailed => 'Could not save the lyrics.';

  @override
  String get lyricPickerFetch => 'Fetch lyrics…';

  @override
  String get lyricsBatchTitle => 'Fetch lyrics for the library';

  @override
  String get lyricsBatchBody =>
      'Azurose searches the enabled providers for every track in these folders.';

  @override
  String get lyricsBatchFolders => 'Folders';

  @override
  String get lyricsBatchAddFolder => 'Add folder…';

  @override
  String get lyricsBatchNoProviders =>
      'Enable at least one lyrics provider in Online sources first.';

  @override
  String get lyricsBatchNoTargets => 'Add at least one folder.';

  @override
  String get lyricsBatchSaveTarget => 'Write lyrics to';

  @override
  String get lyricsBatchSidecar => 'A .lrc file beside each track';

  @override
  String get lyricsBatchEmbed => 'The file\'s lyrics tag';

  @override
  String get lyricsBatchBoth => 'Both';

  @override
  String get lyricsBatchSkip => 'Skip tracks that already have lyrics';

  @override
  String get lyricsBatchStart => 'Start';

  @override
  String get lyricsBatchCancel => 'Cancel batch';

  @override
  String get lyricsBatchDiscovering => 'Discovering audio files…';

  @override
  String lyricsBatchProgress(int processed, int total) {
    return '$processed of $total';
  }

  @override
  String lyricsBatchRunning(int processed, int total) {
    return 'Fetching lyrics · $processed of $total';
  }

  @override
  String get lyricsBatchFinishedTitle => 'Lyrics batch finished';

  @override
  String get lyricsBatchCancelledTitle => 'Lyrics batch cancelled';

  @override
  String lyricsBatchSummary(
    int synced,
    int plain,
    int skipped,
    int notFound,
    int failed,
  ) {
    return '$synced synced · $plain plain · $skipped skipped · $notFound not found · $failed failed';
  }

  @override
  String get lyricsBatchMinimize => 'Minimize';

  @override
  String get tagEditorTitle => 'Edit tags';

  @override
  String tagEditorTitleCount(int count) {
    return 'Edit tags · $count tracks';
  }

  @override
  String get tagEditorDescription =>
      'Only changed fields are written into the files.';

  @override
  String get tagFieldTitle => 'Title';

  @override
  String get tagFieldArtist => 'Artist';

  @override
  String get tagFieldAlbum => 'Album';

  @override
  String get tagFieldAlbumArtist => 'Album artist';

  @override
  String get tagFieldYear => 'Year';

  @override
  String get tagFieldTrack => 'Track number';

  @override
  String get tagFieldDisc => 'Disc number';

  @override
  String get tagFieldCover => 'Cover';

  @override
  String get tagFieldLyrics => 'Lyrics';

  @override
  String get tagLyricsClear => 'Clear lyrics';

  @override
  String get tagSaveFailed => 'Some files could not be saved:';

  @override
  String tagSaved(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '# tags saved',
      one: 'Tag saved',
    );
    return '$_temp0';
  }

  @override
  String get tagDiscardTitle => 'Discard your changes?';

  @override
  String get tagDiscardBody => 'Unsaved edits will be lost.';

  @override
  String get tagDiscardKeep => 'Keep editing';

  @override
  String get tagInvalidNumber => 'Enter a whole number.';

  @override
  String get tagNothingChanged => 'Nothing to save.';

  @override
  String get smartEditorNew => 'New smart playlist';

  @override
  String get smartEditorEdit => 'Edit smart playlist';

  @override
  String get smartName => 'Name';

  @override
  String get smartNameRequired => 'Enter a name';

  @override
  String get smartMatch => 'Match';

  @override
  String get smartMatchAll => 'All';

  @override
  String get smartMatchAny => 'Any';

  @override
  String get smartMatchSuffix => 'of these rules';

  @override
  String get smartAddRule => 'Add rule';

  @override
  String get smartRemoveRule => 'Remove this rule';

  @override
  String get smartOrder => 'Order';

  @override
  String get smartLimit => 'Limit';

  @override
  String get smartLimitNone => 'None';

  @override
  String get smartSortAlbum => 'Album order';

  @override
  String get smartSortAddedDesc => 'Recently added';

  @override
  String get smartSortPlaysDesc => 'Most played';

  @override
  String get smartSortPlayedDesc => 'Recently played';

  @override
  String get smartSortTitle => 'Title (A–Z)';

  @override
  String get smartSortRandom => 'Random';

  @override
  String get smartFieldTitle => 'Title';

  @override
  String get smartFieldArtist => 'Artist';

  @override
  String get smartFieldAlbum => 'Album';

  @override
  String get smartFieldCodec => 'Format';

  @override
  String get smartFieldBits => 'Bit depth';

  @override
  String get smartFieldRate => 'Sample rate';

  @override
  String get smartFieldYear => 'Year';

  @override
  String get smartFieldDuration => 'Length';

  @override
  String get smartFieldPlays => 'Plays';

  @override
  String get smartFieldPlayed => 'Last played';

  @override
  String get smartFieldAdded => 'Added';

  @override
  String get smartFieldLiked => 'Favorite';

  @override
  String get smartOpContains => 'contains';

  @override
  String get smartOpNotContains => 'does not contain';

  @override
  String get smartOpIs => 'is';

  @override
  String get smartOpIsNot => 'is not';

  @override
  String get smartOpGte => 'at least';

  @override
  String get smartOpLte => 'at most';

  @override
  String get smartOpEq => 'equals';

  @override
  String get smartOpWithin => 'within';

  @override
  String get smartOpNotWithin => 'not within';

  @override
  String get smartOpNever => 'never';

  @override
  String get smartOpYes => 'yes';

  @override
  String get smartOpNo => 'no';

  @override
  String get smartRuleValue => 'Value';

  @override
  String get playlistsSmartSection => 'Smart playlists';

  @override
  String get playlistsCustomSection => 'Playlists';

  @override
  String get playlistsEmpty => 'No playlists yet';

  @override
  String get playlistsEmptyBody => 'Create one with New playlist.';

  @override
  String get playlistCreateTitle => 'New playlist';

  @override
  String get playlistRenameTitle => 'Rename playlist';

  @override
  String get playlistName => 'Playlist name';

  @override
  String playlistDeleteTitle(String name) {
    return 'Delete “$name”?';
  }

  @override
  String get playlistDeleteBody =>
      'The playlist is removed; your music files stay where they are.';

  @override
  String playlistSongs(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks',
      one: '1 track',
      zero: 'No tracks',
    );
    return '$_temp0';
  }

  @override
  String get shortcutsDialogTitle => 'Keyboard shortcuts';

  @override
  String get shortcutsSearch => 'Search shortcuts';

  @override
  String get shortcutsNoMatches => 'No matching shortcuts';

  @override
  String get shortcutsOpen => 'Open the shortcuts sheet';

  @override
  String get shortcutsSheetDescription =>
      'Every action, in one searchable list.';

  @override
  String get audioPanelTitle => 'Audio';

  @override
  String get audioPanelBitPerfect => 'Bit-perfect status';

  @override
  String get audioPanelRefresh => 'Refresh devices';

  @override
  String get audioPanelEqualizer => 'Open the equalizer';

  @override
  String audioPanelEqualizerProfile(String name) {
    return 'Profile: $name';
  }

  @override
  String get audioPanelOpenSettings => 'Audio settings';

  @override
  String get audioPanelNotDirect => 'Shared output';

  @override
  String get audioPanelDirect => 'Direct output';

  @override
  String get lyricsBatchOpen => 'Fetch lyrics…';

  @override
  String get lyricsBatchOpenDescription =>
      'Search the enabled providers for every track in your folders.';

  @override
  String confirmRemoveAlbumsTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '# albums',
      one: 'this album',
    );
    return 'Remove $_temp0 from your library?';
  }

  @override
  String get confirmRemoveAlbumsBody =>
      'Your music files stay where they are. If the folder is still in your library, a rescan adds them back.';

  @override
  String get addToPlaylistTitle => 'Add to playlist';

  @override
  String get addToPlaylistNew => 'New playlist…';

  @override
  String get addToPlaylistSearch => 'Search playlists';

  @override
  String addToPlaylistAdded(String name) {
    return 'Added “$name”';
  }

  @override
  String addToPlaylistRemoved(String name) {
    return 'Removed from “$name”';
  }

  @override
  String get commonDelete => 'Delete';

  @override
  String playlistDeleted(String name) {
    return 'Deleted “$name”';
  }

  @override
  String get playlistsFavorites => 'Favorites';

  @override
  String get pickerTypeImagePath => 'Enter the image path';

  @override
  String get pickerImagePathLabel => 'Image path';

  @override
  String get pickerTypeFolderPath => 'Enter the folder path';

  @override
  String get pickerFolderPathLabel => 'Folder path';

  @override
  String get pickerUnavailableBody =>
      'The system picker isn\'t available here.';

  @override
  String get coverPickerSearchFailed => 'Could not search for covers.';

  @override
  String get lyricPickerSearchFailed => 'Could not search for lyrics.';

  @override
  String get bitPerfectReasonVolume => 'Volume is applied digitally';

  @override
  String get bitPerfectReasonEqualizer => 'Equalizer is active';

  @override
  String get bitPerfectReasonReplayGain => 'ReplayGain is applied';

  @override
  String get bitPerfectReasonResampling => 'The sample rate is resampled';

  @override
  String get bitPerfectReasonChannelMixing => 'Channels are mixed';

  @override
  String get bitPerfectReasonBitDepthReduction => 'The bit depth is reduced';

  @override
  String get bitPerfectReasonLossyCodec => 'The source is lossy';

  @override
  String get bitPerfectReasonSharedOutput => 'The output is shared';

  @override
  String get bitPerfectReasonHardwareUnavailable =>
      'Direct hardware is unavailable';

  @override
  String get bitPerfectReasonOther => 'Another stage alters the signal';

  @override
  String get playlistReorderHandle => 'Drag to reorder';

  @override
  String playlistDetailSubtitle(num count, Object duration) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tracks',
      one: '1 track',
      zero: 'No tracks',
    );
    return '$_temp0 · $duration';
  }

  @override
  String get playlistSmartBadge => 'Smart playlist';

  @override
  String get playlistTypeBadge => 'Playlist';

  @override
  String get playlistDetailLoadError => 'Can\'t load this playlist';

  @override
  String get playlistDetailLoadErrorBody =>
      'Check that the music folders are readable, then try again.';

  @override
  String get playlistDetailNotFound => 'This playlist is not here any more';

  @override
  String get playlistDetailNotFoundBody =>
      'It was deleted or the collections file changed.';

  @override
  String get playlistDetailEmpty => 'This playlist is empty';

  @override
  String get playlistDetailEmptyBody =>
      'Add songs from your library to fill it.';

  @override
  String get playlistDetailEmptySmartBody => 'No tracks match these rules yet.';

  @override
  String get playlistDetailAddSongs => 'Add songs';

  @override
  String get playlistLinkImportTitle => 'Import from a link';

  @override
  String get playlistLinkImportBody =>
      'Paste a public Spotify or YouTube Music playlist link. Tracks already in your library are matched; the rest are skipped.';

  @override
  String get playlistLinkUrlLabel => 'Playlist link';

  @override
  String get playlistLinkNameHelper =>
      'Leave empty to use the playlist\'s own name.';

  @override
  String get playlistLinkUrlRequired => 'Enter a playlist link';

  @override
  String get playlistLinkImportEmpty =>
      'No tracks from this link are in your library';

  @override
  String get playlistLinkDefaultName => 'Imported playlist';

  @override
  String get playlistLinkImportFailed => 'Couldn\'t import from this link';

  @override
  String get playlistLinkImporting => 'Matching tracks…';

  @override
  String get playlistLinkImportAction => 'Import';

  @override
  String get playlistBackupImportTitle => 'Import this backup?';

  @override
  String playlistBackupImportBody(num liked, num playlists) {
    String _temp0 = intl.Intl.pluralLogic(
      playlists,
      locale: localeName,
      other: '$playlists playlists',
      one: '1 playlist',
    );
    String _temp1 = intl.Intl.pluralLogic(
      liked,
      locale: localeName,
      other: '$liked favorites',
      one: '1 favorite',
    );
    return 'The backup holds $_temp0 and $_temp1.';
  }

  @override
  String get playlistBackupMerge => 'Merge';

  @override
  String get playlistBackupReplace => 'Replace';

  @override
  String get playlistBackupReplaceTitle =>
      'Replace your favorites and playlists with the backup?';

  @override
  String get playlistBackupReplaceBody =>
      'This replaces every collection with the backup\'s. Your music files stay where they are.';

  @override
  String get playlistImportFile => 'Import playlist or backup…';

  @override
  String get playlistImportLink => 'Import from Spotify or YouTube Music link…';

  @override
  String get playlistsBackupRestore => 'Backup and restore…';

  @override
  String get playlistImportPickerFailed => 'Couldn\'t open the file picker';

  @override
  String get playlistImportStarted => 'Importing…';

  @override
  String get playlistImportUnsupportedFile =>
      'Choose an M3U8 playlist or a ZIP backup';

  @override
  String get playlistImportFailed => 'Couldn\'t read that file';

  @override
  String get playlistsLoadError => 'Can\'t load your playlists';

  @override
  String get playlistsLoadErrorBody =>
      'The collections file could not be read.';

  @override
  String get playlistsSelectPrompt => 'Select a playlist';

  @override
  String get settingsYtmGroupTitle => 'YouTube Music';

  @override
  String get settingsYtmGroupDescription =>
      'Browse, search and stream YouTube Music. Streams play in the queue and never join your library; plays stay in listening history.';

  @override
  String get settingsYtmEnable => 'Enable YouTube Music';

  @override
  String get settingsYtmEnableDescription =>
      'Show the YT Music destination and allow streaming YouTube Music. Replaces Stats in the mobile bar; Stats stays in the Library header.';

  @override
  String get settingsYtmIosWarningTitle => 'Enable YouTube Music?';

  @override
  String get settingsYtmIosWarningBody =>
      'YouTube Music in Azurose is an unofficial integration and is off by default. Using it may conflict with YouTube\'s Terms of Service or stop working at any time. By enabling it, you accept full responsibility for your account and usage.';

  @override
  String get settingsYtmIosWarningConfirm => 'I understand, enable';

  @override
  String get settingsYtmAccount => 'Account';

  @override
  String get settingsYtmAccountDescription =>
      'Manage your YouTube Music sign-in.';

  @override
  String settingsYtmAccountSignedIn(String account) {
    return 'Signed in as $account';
  }

  @override
  String get settingsYtmAccountSignedInGeneric => 'Signed in';

  @override
  String get settingsYtmAccountExpired => 'Session expired';

  @override
  String get settingsYtmAccountSignedOut => 'Signed out';

  @override
  String get settingsYtmSignIn => 'Sign in';

  @override
  String get settingsYtmSignInAgain => 'Sign in again';

  @override
  String get settingsYtmSignOut => 'Sign out';

  @override
  String get settingsYtmSigningIn => 'Signing in…';

  @override
  String get settingsYtmDismissNotice => 'Dismiss';

  @override
  String get settingsYtmQuality => 'Audio quality';

  @override
  String get settingsYtmQualityDescription =>
      'Stream quality for YouTube Music playback.';

  @override
  String get settingsYtmQualityLow => 'Low';

  @override
  String get settingsYtmQualityNormal => 'Normal';

  @override
  String get settingsYtmQualityHigh => 'High';

  @override
  String get settingsYtmAutoplayRadio => 'Auto-play radio at end of queue';

  @override
  String get settingsYtmAutoplayRadioDescription =>
      'When the queue ends on a YouTube Music song, keep playing similar songs.';

  @override
  String get settingsYtmVideoMaxHeight => 'Music video max height';

  @override
  String get settingsYtmVideoMaxHeightDescription =>
      'Highest video resolution used by the music video view.';

  @override
  String get settingsYtmVideoHeight480 => '480p';

  @override
  String get settingsYtmVideoHeight720 => '720p';

  @override
  String get settingsYtmVideoHeight1080 => '1080p';

  @override
  String get settingsYtmVideoAutoplay => 'Auto-play music video';

  @override
  String get settingsYtmVideoAutoplayDescription =>
      'Start the official music video automatically when a YouTube Music track has one.';

  @override
  String get settingsYtmDiscordButton => 'Show YouTube Music button on Discord';

  @override
  String get settingsYtmDiscordButtonDescription =>
      'Add a YouTube Music listen button to Discord Rich Presence.';

  @override
  String get ytmTitle => 'YouTube Music';

  @override
  String get ytmSearchHint => 'Search songs, albums, artists';

  @override
  String get ytmSearchClear => 'Clear search';

  @override
  String get ytmReload => 'Reload';

  @override
  String get ytmSectionHome => 'Home';

  @override
  String get ytmSectionExplore => 'Explore';

  @override
  String get ytmSectionLibrary => 'Library';

  @override
  String get ytmAccount => 'YouTube Music account';

  @override
  String get ytmSignIn => 'Sign in';

  @override
  String get ytmSignInTitle => 'Sign in to YouTube Music';

  @override
  String get ytmSignInBanner =>
      'Sign in to get your mixes, library and liked songs. Without it, browsing and playback still work.';

  @override
  String get ytmReauthBanner =>
      'Your YouTube Music sign-in expired. Sign in again to keep your library and Premium streams.';

  @override
  String get ytmDismiss => 'Dismiss';

  @override
  String get ytmDisabledTitle => 'YouTube Music is off';

  @override
  String get ytmDisabledBody =>
      'Turn on YouTube Music in Settings → Online sources to browse and stream it.';

  @override
  String get ytmOpenOnlineSources => 'Open Online sources';

  @override
  String get ytmLoadMore => 'Load more';

  @override
  String get ytmRetry => 'Try again';

  @override
  String get ytmEmptyFeed => 'Nothing to show here yet.';

  @override
  String ytmEmptySearch(String query) {
    return 'No results for “$query”.';
  }

  @override
  String get ytmSearchFilterAll => 'All';

  @override
  String get ytmSearchFilterSongs => 'Songs';

  @override
  String get ytmSearchFilterAlbums => 'Albums';

  @override
  String get ytmSearchFilterArtists => 'Artists';

  @override
  String get ytmSearchFilterPlaylists => 'Playlists';

  @override
  String get ytmSearching => 'Searching YouTube Music…';

  @override
  String get ytmLibrarySignedOutTitle => 'Sign in to YouTube Music';

  @override
  String get ytmLibrarySignedOutBody =>
      'Sign in to see your liked songs, playlists, albums and artists.';

  @override
  String get ytmLikedSongs => 'Liked songs';

  @override
  String get ytmLikedEmpty => 'No liked songs yet.';

  @override
  String get ytmSavedPlaylists => 'Saved playlists';

  @override
  String get ytmSavedPlaylistsEmpty => 'No saved playlists yet.';

  @override
  String get ytmSavedAlbums => 'Saved albums';

  @override
  String get ytmSavedAlbumsEmpty => 'No saved albums yet.';

  @override
  String get ytmSavedArtists => 'Saved artists';

  @override
  String get ytmSavedArtistsEmpty => 'No saved artists yet.';

  @override
  String get ytmStartRadio => 'Start radio';

  @override
  String get ytmLike => 'Like';

  @override
  String get ytmUnlike => 'Unlike';

  @override
  String get ytmOpenInYoutubeMusic => 'Open in YouTube Music';

  @override
  String ytmTrackSubtitle(String artist, String album) {
    return '$artist · $album';
  }

  @override
  String get ytmTopSongs => 'Top songs';

  @override
  String get ytmAlbums => 'Albums';

  @override
  String get ytmSingles => 'Singles & EPs';

  @override
  String get ytmSignInDialogTitle => 'Sign in to YouTube Music';

  @override
  String get ytmSignInIntro =>
      'Azurose keeps cookies on this device only and never includes them in backups.';

  @override
  String get ytmSignInWithYoutubeMusic => 'Sign in with YouTube Music';

  @override
  String get ytmSignInWebViewHint =>
      'Opens YouTube Music in an in-app browser. Sign in with your Google account, then return here.';

  @override
  String get ytmImportFromBrowser => 'Import from browser';

  @override
  String get ytmDetectedBrowsers => 'Browsers on this computer';

  @override
  String get ytmNoBrowsersDetected =>
      'No browsers detected. Import a cookies.txt file or paste a Cookie header instead.';

  @override
  String get ytmDetectingBrowsers => 'Looking for browsers…';

  @override
  String get ytmImportCookiesFile => 'Import cookies.txt';

  @override
  String get ytmPasteCookieHeader => 'Paste Cookie header';

  @override
  String get ytmCookiesFileTitle => 'Import cookies.txt';

  @override
  String get ytmCookiesFileLabel => 'Path to cookies.txt';

  @override
  String get ytmCookiesFileHint =>
      'Export cookies for music.youtube.com as a Netscape cookies.txt file.';

  @override
  String get ytmPasteCookiesTitle => 'Paste Cookie header';

  @override
  String get ytmPasteCookiesBody =>
      'Paste a Cookie header copied from music.youtube.com (browser developer tools), or the contents of a cookies.txt export.';

  @override
  String get ytmPasteCookiesPlaceholder => 'SAPISID=…; __Secure-3PAPISID=…';

  @override
  String get ytmImport => 'Import';

  @override
  String get ytmClose => 'Close';

  @override
  String get ytmSignInFallbacks => 'Or use another sign-in method';

  @override
  String get ytmSignInPrivacyNote =>
      'The sign-in stays on this device only. It is never included in backups or exports.';

  @override
  String get ytmCookieImportFailed => 'Couldn\'t import those cookies';

  @override
  String get ytmSignOutFailed => 'Couldn\'t sign out';

  @override
  String get ytmErrorDisabledTitle => 'YouTube Music isn\'t available';

  @override
  String get ytmErrorDisabledBody =>
      'This build doesn\'t include YouTube Music support.';

  @override
  String get ytmErrorNotSignedInTitle => 'Sign in to YouTube Music';

  @override
  String get ytmErrorNotSignedInBody =>
      'Sign in to use your YouTube Music library, liked songs and playlists.';

  @override
  String get ytmErrorAuthExpiredTitle => 'Your YouTube Music sign-in expired';

  @override
  String get ytmErrorAuthExpiredBody =>
      'Sign in again to keep your library and Premium streams.';

  @override
  String get ytmErrorOfflineTitle => 'Can\'t reach YouTube Music';

  @override
  String get ytmErrorOfflineBody =>
      'Check your internet connection and try again.';

  @override
  String get ytmErrorUnsupportedTitle => 'Not available on this device';

  @override
  String get ytmErrorUnsupportedBody =>
      'This action isn\'t supported in YouTube Music here.';

  @override
  String get ytmErrorGenericTitle => 'Couldn\'t load YouTube Music';

  @override
  String get ytmErrorGenericBody => 'Something went wrong. Try again.';

  @override
  String get ytmActionFailed => 'That didn\'t work. Try again.';

  @override
  String get playerVideoModeCover => 'Cover';

  @override
  String get playerVideoModeVideo => 'Video';

  @override
  String get playerVideoLoading => 'Loading video…';

  @override
  String get playerVideoUnavailable => 'No music video for this track';

  @override
  String get playerVideoHidePanel => 'Hide lyrics & queue (T)';

  @override
  String get playerVideoShowPanel => 'Show lyrics & queue (T)';

  @override
  String get playerVideoPanelHint =>
      'Tip: double-click the video or press T to hide lyrics & queue';

  @override
  String get ytmCloseDialog => 'Close sign-in dialog';

  @override
  String librarySortBy(String field) {
    return 'Sort: $field';
  }

  @override
  String playlistsCounts(int custom, int smart) {
    return '$custom custom · $smart smart';
  }

  @override
  String get noticeScanFailed => 'Library scan failed';

  @override
  String get noticeScanInProgress => 'A scan is already in progress';

  @override
  String get noticeLibraryError => 'Library error';

  @override
  String noticeReplayGainFinished(int tagged) {
    return 'ReplayGain complete · $tagged tagged';
  }

  @override
  String get noticeReplayGainUpToDate =>
      'ReplayGain complete · all tracks up to date';

  @override
  String get noticeReplayGainCancelled => 'ReplayGain cancelled';

  @override
  String noticeReplayGainCancelledPartial(int tagged) {
    return 'ReplayGain cancelled · $tagged tagged, changes kept';
  }

  @override
  String get noticeReplayGainFailed => 'ReplayGain scan failed';

  @override
  String get noticeReplayGainNotAvailable =>
      'ReplayGain scanner is not available in this build';

  @override
  String get noticeReplayGainEmpty => 'No tracks available for ReplayGain';

  @override
  String get noticeReplayGainAlbumNotFound => 'Album not found for ReplayGain';

  @override
  String get noticeLyricsNotSaved => 'Couldn\'t save lyrics';

  @override
  String noticeLyricsBatchFinished(int saved) {
    return 'Lyrics batch complete · $saved saved';
  }

  @override
  String get noticeLyricsBatchCancelled => 'Lyrics batch cancelled';

  @override
  String get noticeCoverSet => 'Cover updated';

  @override
  String get noticeCoverFailed => 'Couldn\'t update cover';

  @override
  String get noticeArtistPictureSet => 'Artist picture updated';

  @override
  String get noticeArtistPictureReset => 'Artist picture reset';

  @override
  String get noticeArtistPictureRefreshed => 'Artist picture refreshed';

  @override
  String get noticeArtistPictureNotFound => 'No artist picture found';

  @override
  String get noticeArtistPictureFailed => 'Couldn\'t update artist picture';

  @override
  String get noticeArtistPicturesCleared => 'Artist pictures cache cleared';

  @override
  String get noticeBackupExported => 'Backup exported';

  @override
  String get noticePlaylistExported => 'Playlist exported';

  @override
  String get noticeExportFailed => 'Export failed';

  @override
  String get noticeBackupImported => 'Backup imported';

  @override
  String noticePlaylistImported(String name) {
    return 'Imported “$name”';
  }

  @override
  String get noticePlaylistImportedGeneric => 'Playlist imported';

  @override
  String get noticeImportFailed => 'Import failed';

  @override
  String get noticeImportEmpty => 'Nothing to import from that file';

  @override
  String get noticeImportInProgress => 'Another import is already running';

  @override
  String noticeOutputDeviceLost(String device) {
    return 'Output device “$device” disconnected';
  }

  @override
  String get noticeOutputDeviceLostGeneric =>
      'Audio output device disconnected';

  @override
  String get noticeOutputSwitchFailed => 'Couldn\'t switch audio output';

  @override
  String get noticeAudioEngineFailed => 'Audio engine error';

  @override
  String get noticeCrossfadeFailed => 'Couldn\'t apply crossfade';

  @override
  String get noticeDirectVolumeLocked =>
      'Volume is controlled by the DAC in bit-perfect mode';

  @override
  String noticeListensImported(int added) {
    return 'Imported $added listens';
  }

  @override
  String noticeListensExported(int count) {
    return 'Exported $count listens';
  }

  @override
  String get noticeListensImportFailed => 'Couldn\'t import listening history';
}
