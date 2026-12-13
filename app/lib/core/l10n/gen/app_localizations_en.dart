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
}
