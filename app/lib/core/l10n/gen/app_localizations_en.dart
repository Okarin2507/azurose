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
  String get playerCloseFull => 'Close full player';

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
  String get playerCoverSwipeNext => 'Next track';

  @override
  String get playerCoverSwipePrevious => 'Previous track';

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
  String get libraryFilterAlbumsHint => 'Filter albums';

  @override
  String get libraryFilterArtistsHint => 'Filter artists';

  @override
  String get libraryFilterTracksHint => 'Filter tracks';

  @override
  String get libraryClearFilter => 'Clear filter';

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
  String get libraryAddMusicUnavailable =>
      'The system folder picker isn\'t available here.';
}
