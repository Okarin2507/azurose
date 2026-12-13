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
}
