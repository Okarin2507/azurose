import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'gen/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegates.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        ...GlobalMaterialLocalizations.delegates,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[Locale('en')];

  /// The application name, used by the window title and the app bar.
  ///
  /// In en, this message translates to:
  /// **'Azurose'**
  String get appTitle;

  /// Destination 1: albums, artists and tracks (UX_SPEC §2.1).
  ///
  /// In en, this message translates to:
  /// **'Library'**
  String get navLibrary;

  /// Destination 2: favorites, custom and smart playlists (UX_SPEC §2.1).
  ///
  /// In en, this message translates to:
  /// **'Playlists'**
  String get navPlaylists;

  /// Destination 3: global search (UX_SPEC §2.1).
  ///
  /// In en, this message translates to:
  /// **'Search'**
  String get navSearch;

  /// Destination 4: listening statistics (UX_SPEC §2.1).
  ///
  /// In en, this message translates to:
  /// **'Stats'**
  String get navStats;

  /// Destination 5: grouped settings (UX_SPEC §2.1).
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get navSettings;

  /// Library tab for the album grid.
  ///
  /// In en, this message translates to:
  /// **'Albums'**
  String get libraryAlbumsTab;

  /// Library tab for the artist list.
  ///
  /// In en, this message translates to:
  /// **'Artists'**
  String get libraryArtistsTab;

  /// Library tab for the track list.
  ///
  /// In en, this message translates to:
  /// **'Tracks'**
  String get libraryTracksTab;

  /// Empty state of the album grid (UX_SPEC §8.1 S2: "Library is empty").
  ///
  /// In en, this message translates to:
  /// **'Library is empty'**
  String get libraryEmpty;

  /// Call to action of the empty library state (UX_SPEC §8.1 S2).
  ///
  /// In en, this message translates to:
  /// **'Add music'**
  String get libraryAddMusic;

  /// Error state of the album grid when the bridge query fails (UX_SPEC §8.1 S2).
  ///
  /// In en, this message translates to:
  /// **'Can\'t read your library'**
  String get libraryLoadError;

  /// Retry action of the library error state (UX_SPEC §8.1 S2).
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get libraryRetry;

  /// Track count shown under an album name.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{No tracks} =1{1 track} other{{count} tracks}}'**
  String albumTrackCount(int count);

  /// Title of the player bar when no track is loaded.
  ///
  /// In en, this message translates to:
  /// **'Nothing playing'**
  String get playerNothingPlaying;

  /// Play button label and tooltip.
  ///
  /// In en, this message translates to:
  /// **'Play'**
  String get playerPlay;

  /// Pause button label and tooltip.
  ///
  /// In en, this message translates to:
  /// **'Pause'**
  String get playerPause;

  /// Play button tooltip on desktop, including its shortcut (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Play (Space)'**
  String get playerPlayTooltip;

  /// Pause button tooltip on desktop, including its shortcut (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Pause (Space)'**
  String get playerPauseTooltip;

  /// Previous-track button label.
  ///
  /// In en, this message translates to:
  /// **'Previous'**
  String get playerPrevious;

  /// Previous-track tooltip. Ctrl+← is tier 2 and works from lists.
  ///
  /// In en, this message translates to:
  /// **'Previous (Ctrl+←)'**
  String get playerPreviousTooltip;

  /// Next-track button label.
  ///
  /// In en, this message translates to:
  /// **'Next'**
  String get playerNext;

  /// Next-track tooltip. Ctrl+→ is tier 2 and works from lists.
  ///
  /// In en, this message translates to:
  /// **'Next (Ctrl+→)'**
  String get playerNextTooltip;

  /// Accessibility label of the seek slider.
  ///
  /// In en, this message translates to:
  /// **'Seek'**
  String get playerSeek;

  /// Cover tab of the compact full player (UX_SPEC §4.7, UX-D21).
  ///
  /// In en, this message translates to:
  /// **'Playing'**
  String get playerTabPlaying;

  /// Audio tab of the compact full player and the wide layer's audio button (UX_SPEC §4.7).
  ///
  /// In en, this message translates to:
  /// **'Audio'**
  String get playerAudio;

  /// Artist and album line of the full player (UX_SPEC §4.7).
  ///
  /// In en, this message translates to:
  /// **'{artist} · {album}'**
  String playerArtistAlbum(String artist, String album);

  /// Header title of the wide full player: the now-playing label with the current album (UX_SPEC §4.7).
  ///
  /// In en, this message translates to:
  /// **'Now playing · {album}'**
  String fullPlayerTitle(String album);

  /// Tooltip of the full player's close button (UX_SPEC §4.7).
  ///
  /// In en, this message translates to:
  /// **'Close full player (Esc)'**
  String get playerCloseFull;

  /// Empty state of the full player when no track is loaded (UX_SPEC §8.1 S11).
  ///
  /// In en, this message translates to:
  /// **'Play something from your library and it will show here.'**
  String get playerNothingPlayingBody;

  /// Error state of the full player when playback of the current file failed (UX_SPEC §8.1 S11).
  ///
  /// In en, this message translates to:
  /// **'Can\'t play this file'**
  String get playerPlaybackFailed;

  /// Action of the playback-failed state: skip to the next track (UX_SPEC §8.1 S11).
  ///
  /// In en, this message translates to:
  /// **'Skip'**
  String get playerSkipTrack;

  /// Spec chip of the full player for a streamed track: codec, sample rate and bitrate (UX_SPEC §4.7, from StreamInfo).
  ///
  /// In en, this message translates to:
  /// **'{codec} · {rate} kHz · {bitrate} kbps'**
  String playerSpecStream(String codec, String rate, int bitrate);

  /// Spec chip of the full player for a local lossless file: codec, sample rate, bit depth and bitrate (D-28, from TrackRef).
  ///
  /// In en, this message translates to:
  /// **'{codec} · {rate} kHz · {bits}-bit · {bitrate} kbps'**
  String playerSpecLocalFull(String codec, String rate, int bits, int bitrate);

  /// Spec chip for a local file with known bit depth but unknown bitrate (D-28).
  ///
  /// In en, this message translates to:
  /// **'{codec} · {rate} kHz · {bits}-bit'**
  String playerSpecLocalNoBitrate(String codec, String rate, int bits);

  /// Spec chip for a local lossy file: codec, sample rate and bitrate, no bit depth (D-28).
  ///
  /// In en, this message translates to:
  /// **'{codec} · {rate} kHz · {bitrate} kbps'**
  String playerSpecLocalLossy(String codec, String rate, int bitrate);

  /// Spec chip for a local file with only codec and sample rate known (D-28).
  ///
  /// In en, this message translates to:
  /// **'{codec} · {rate} kHz'**
  String playerSpecLocalRateOnly(String codec, String rate);

  /// Semantics hint of the compact cover swipes (UX_SPEC §4.7: sideways changes track, down closes).
  ///
  /// In en, this message translates to:
  /// **'Swipe sideways to change track, down to close'**
  String get playerCoverSwipeHint;

  /// Heading of a destination placeholder in P4; P5 builds the real screen.
  ///
  /// In en, this message translates to:
  /// **'Coming soon'**
  String get placeholderTitle;

  /// Body of a destination placeholder in P4.
  ///
  /// In en, this message translates to:
  /// **'This screen arrives with the P5 work packages.'**
  String get placeholderBody;

  /// Back button label on a detail page (UX_SPEC §2.3: one template).
  ///
  /// In en, this message translates to:
  /// **'Back to {parent}'**
  String backTo(String parent);

  /// Hint text of the search field (UX_SPEC §2.5).
  ///
  /// In en, this message translates to:
  /// **'Search your library'**
  String get searchHint;

  /// The type chip that shows every search group (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get searchFilterAll;

  /// Hint text of the Search page field on Compact (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'Search tracks, albums, artists'**
  String get searchCompactHint;

  /// Heading of one search result group, with its hit count (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'{name} ({count})'**
  String searchGroupHeading(String name, int count);

  /// Expands one search group to all its returned hits (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'Show all {count}'**
  String searchShowAll(int count);

  /// No-hits title of global search (UX_SPEC §8.1 S8).
  ///
  /// In en, this message translates to:
  /// **'Nothing matches “{query}”'**
  String searchNothingMatches(String query);

  /// Body of the search no-hits state (UX_SPEC §8.1 S8).
  ///
  /// In en, this message translates to:
  /// **'Try fewer words'**
  String get searchTryFewerWords;

  /// Error title of global search (UX_SPEC §8.1 S8).
  ///
  /// In en, this message translates to:
  /// **'Search failed'**
  String get searchFailed;

  /// Partial state of a search group the engine capped (UX_SPEC §4.5, §8.1 S8).
  ///
  /// In en, this message translates to:
  /// **'Showing the first {count}. Refine your search.'**
  String searchTruncated(int count);

  /// Heading of the recent-searches list on the idle Search page (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'Recent searches'**
  String get searchRecentTitle;

  /// Clears every recent search (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'Clear recent searches'**
  String get searchClearRecents;

  /// Tooltip of one recent search's remove button (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'Remove recent search'**
  String get searchRemoveRecent;

  /// Keyboard hint under the search results; each placeholder is a formatted shortcut (UX_SPEC §4.5).
  ///
  /// In en, this message translates to:
  /// **'{play} the top hit · {queue} adds it to the queue · {down} moves into the results'**
  String searchKeyboardHint(String play, String queue, String down);

  /// Shuffle toggle label (UX_SPEC §7.1).
  ///
  /// In en, this message translates to:
  /// **'Shuffle'**
  String get playerShuffle;

  /// Repeat toggle label (UX_SPEC §7.1).
  ///
  /// In en, this message translates to:
  /// **'Repeat'**
  String get playerRepeat;

  /// Volume slider label (UX_SPEC §7.1).
  ///
  /// In en, this message translates to:
  /// **'Volume'**
  String get playerVolume;

  /// Mute toggle label (UX_SPEC §7.1).
  ///
  /// In en, this message translates to:
  /// **'Mute'**
  String get playerMute;

  /// Full-player toggle label (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'Full player'**
  String get playerFull;

  /// Supporting-pane tab name (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'Up next'**
  String get paneUpNext;

  /// Supporting-pane tab name (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'Lyrics'**
  String get paneLyrics;

  /// Cancel button of a dialog (UX_SPEC §4.6 save-queue dialog).
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get dialogCancel;

  /// Heading of the current-track block in the Up next pane (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Now playing'**
  String get queueNowPlaying;

  /// Heading of the user section of the queue, with its upcoming count (UX_SPEC §4.6, O-15).
  ///
  /// In en, this message translates to:
  /// **'Play next · {count}'**
  String queuePlayNextHeading(int count);

  /// Heading of the source section of the queue: source title, cursor and length (UX_SPEC §4.6, O-15).
  ///
  /// In en, this message translates to:
  /// **'Next from {source} · {cursor} of {total}'**
  String queueNextFromHeading(String source, int cursor, int total);

  /// Source-section heading when the engine reported no source title (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Next up'**
  String get queueNextUpHeading;

  /// Clear button in the Play next heading (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Clear'**
  String get queueClearShort;

  /// Pane menu action clearing only the user section (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Clear play next'**
  String get queueClearPlayNext;

  /// Pane menu action scrolling back to the playing row (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Go to current track'**
  String get queueGoToCurrent;

  /// Pane menu action opening the save-queue dialog (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Save queue as playlist…'**
  String get actionSaveQueueAsPlaylist;

  /// Footer button of the Up next pane saving the queue (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Save as playlist'**
  String get queueSaveAsPlaylist;

  /// Title of the save-queue name dialog (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Save queue as playlist'**
  String get queueSaveDialogTitle;

  /// Confirm button of the save-queue dialog (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Save'**
  String get queueSaveAction;

  /// Text field label of the save-queue dialog (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Playlist name'**
  String get queuePlaylistNameLabel;

  /// Empty state of the Up next pane (UX_SPEC §8.1 S9).
  ///
  /// In en, this message translates to:
  /// **'Nothing in the queue'**
  String get queueEmptyTitle;

  /// Call to action of the empty queue state, opening the Library (UX_SPEC §8.1 S9).
  ///
  /// In en, this message translates to:
  /// **'Play something from your library'**
  String get queueEmptyAction;

  /// Error state of the Up next pane (UX_SPEC §8.1 S9).
  ///
  /// In en, this message translates to:
  /// **'Can\'t load the queue'**
  String get queueLoadError;

  /// Default name prefilled in the save-queue dialog: the date formatted for the locale (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Queue · {date}'**
  String queueSaveDefaultName(String date);

  /// Upcoming-track count in the Up next pane footer (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 track} other{{count} tracks}}'**
  String queueFooterTracks(int count);

  /// Up next footer when every upcoming track is loaded: count plus total duration (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 track} other{{count} tracks}} · {duration}'**
  String queueFooterSummary(int count, String duration);

  /// Error state of the Lyrics tab when loading the lyrics failed (UX_SPEC §8.1 S10).
  ///
  /// In en, this message translates to:
  /// **'Can\'t read the lyrics file'**
  String get lyricsLoadError;

  /// Button loading the next page of a long queue section (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Show more'**
  String get queueShowMore;

  /// Selection count in the queue selection bar (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 selected} other{{count} selected}}'**
  String queueSelectedCount(int count);

  /// Button removing the selected queue rows (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get queueRemoveSelected;

  /// Tooltip of the queue selection bar's clear button (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Clear selection'**
  String get queueClearSelection;

  /// Semantics label of a queue row's drag handle (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Drag to reorder'**
  String get queueDragHandle;

  /// Tooltip of the Up next pane's overflow menu (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Queue options'**
  String get queueOpenMenu;

  /// Loading state of the Lyrics tab (UX_SPEC §8.1 S10).
  ///
  /// In en, this message translates to:
  /// **'Loading lyrics'**
  String get lyricsLoading;

  /// Empty state of the Lyrics tab (UX_SPEC §8.1 S10).
  ///
  /// In en, this message translates to:
  /// **'No lyrics for this track'**
  String get lyricsNoneTitle;

  /// Button fetching lyrics online for the current track (UX_SPEC §4.6, §8.1 S10).
  ///
  /// In en, this message translates to:
  /// **'Search online'**
  String get lyricsSearchOnline;

  /// Button reloading the current track's lyrics (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Reload'**
  String get lyricsReload;

  /// Sync state of synced lyrics in the Lyrics tab header (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Synced'**
  String get lyricsSynced;

  /// Sync state of plain lyrics in the Lyrics tab header (UX_SPEC §8.1 S10).
  ///
  /// In en, this message translates to:
  /// **'Not synced'**
  String get lyricsNotSynced;

  /// Header line of the Lyrics tab: lyrics source and sync state (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Source: {source} · {state}'**
  String lyricsSourceLine(String source, String state);

  /// Snackbar when an online lyrics search finds nothing to apply (UX_SPEC §8.1 S10).
  ///
  /// In en, this message translates to:
  /// **'No lyrics found online'**
  String get lyricsSearchNone;

  /// Snackbar when the lyrics providers cannot be reached (UX_SPEC §8.1 S10 offline).
  ///
  /// In en, this message translates to:
  /// **'Can\'t reach the lyrics providers'**
  String get lyricsSearchUnreachable;

  /// Title of the ? shortcuts sheet (UX_SPEC §9).
  ///
  /// In en, this message translates to:
  /// **'Keyboard shortcuts'**
  String get shortcutsSheet;

  /// Shown when the Rust engine or the bridge fails during bootstrap.
  ///
  /// In en, this message translates to:
  /// **'Azurose could not start'**
  String get startupFailed;

  /// Second line of the startup failure screen.
  ///
  /// In en, this message translates to:
  /// **'Restart the app. Details are in native-error.log in the app data folder.'**
  String get startupFailedHint;

  /// Empty state of the album detail track list (UX_SPEC §8.1 S3).
  ///
  /// In en, this message translates to:
  /// **'This album has no tracks'**
  String get albumEmpty;

  /// Title of the error state when the engine event stream ends unexpectedly.
  ///
  /// In en, this message translates to:
  /// **'Lost the connection to the player engine'**
  String get engineDisconnected;

  /// Body of the engine disconnect state (UX_SPEC §8 rules: one sentence plus a retry).
  ///
  /// In en, this message translates to:
  /// **'Try again. If it keeps happening, restart Azurose; details are in native-error.log.'**
  String get engineDisconnectedHint;

  /// The artist and year line under an album's title (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'{artist} · {year}'**
  String albumCardSubtitle(String artist, int year);

  /// Accessibility label of the equalizer glyph on the playing track row.
  ///
  /// In en, this message translates to:
  /// **'Playing'**
  String get trackPlaying;

  /// Tooltip of a row or card overflow menu (UX_SPEC §7, O1).
  ///
  /// In en, this message translates to:
  /// **'More options'**
  String get actionMoreOptions;

  /// Track, album, artist and playlist action (UX_SPEC §7.1).
  ///
  /// In en, this message translates to:
  /// **'Play next'**
  String get actionPlayNext;

  /// Track, album, artist and playlist action (UX_SPEC §7.1).
  ///
  /// In en, this message translates to:
  /// **'Add to queue'**
  String get actionAddToQueue;

  /// Add the item to the Favorites collection.
  ///
  /// In en, this message translates to:
  /// **'Add to favorites'**
  String get actionAddToFavorites;

  /// Remove the item from the Favorites collection.
  ///
  /// In en, this message translates to:
  /// **'Remove from favorites'**
  String get actionRemoveFromFavorites;

  /// Open the add-to-playlist picker (UX_SPEC O3).
  ///
  /// In en, this message translates to:
  /// **'Add to playlist…'**
  String get actionAddToPlaylist;

  /// Remove a row from the playlist it is shown in.
  ///
  /// In en, this message translates to:
  /// **'Remove from this playlist'**
  String get actionRemoveFromPlaylist;

  /// Remove a row from the queue.
  ///
  /// In en, this message translates to:
  /// **'Remove from queue'**
  String get actionRemoveFromQueue;

  /// Move a queue or playlist row up (Alt+Up).
  ///
  /// In en, this message translates to:
  /// **'Move up'**
  String get actionMoveUp;

  /// Move a queue or playlist row down (Alt+Down).
  ///
  /// In en, this message translates to:
  /// **'Move down'**
  String get actionMoveDown;

  /// Jump to a queue row and start it.
  ///
  /// In en, this message translates to:
  /// **'Play now'**
  String get actionPlayNow;

  /// Open the album of the selected track.
  ///
  /// In en, this message translates to:
  /// **'Go to album'**
  String get actionGoToAlbum;

  /// Open the artist of the selected album or track.
  ///
  /// In en, this message translates to:
  /// **'Go to artist'**
  String get actionGoToArtist;

  /// Open the track tag editor (UX_SPEC O5).
  ///
  /// In en, this message translates to:
  /// **'Edit tags…'**
  String get actionEditTags;

  /// Open the album tag editor (UX_SPEC O5).
  ///
  /// In en, this message translates to:
  /// **'Edit album tags…'**
  String get actionEditAlbumTags;

  /// The album danger action; it confirms first (UX_SPEC §8.3).
  ///
  /// In en, this message translates to:
  /// **'Remove from library…'**
  String get actionRemoveFromLibrary;

  /// Open the item's detail page.
  ///
  /// In en, this message translates to:
  /// **'Open'**
  String get actionOpen;

  /// Create a custom playlist (UX_SPEC O7).
  ///
  /// In en, this message translates to:
  /// **'New playlist…'**
  String get actionNewPlaylist;

  /// Create a smart playlist (UX_SPEC O7).
  ///
  /// In en, this message translates to:
  /// **'New smart playlist…'**
  String get actionNewSmartPlaylist;

  /// Rename a custom playlist (F2).
  ///
  /// In en, this message translates to:
  /// **'Rename'**
  String get actionRename;

  /// Pick a cover for a custom playlist.
  ///
  /// In en, this message translates to:
  /// **'Change cover…'**
  String get actionChangeCover;

  /// Remove a custom playlist's cover.
  ///
  /// In en, this message translates to:
  /// **'Remove cover'**
  String get actionRemoveCover;

  /// Open the smart playlist editor (Ctrl+E).
  ///
  /// In en, this message translates to:
  /// **'Edit rules…'**
  String get actionEditRules;

  /// Export a playlist as an M3U8 file.
  ///
  /// In en, this message translates to:
  /// **'Export as M3U8'**
  String get actionExportM3U8;

  /// Export a custom playlist as a ZIP file.
  ///
  /// In en, this message translates to:
  /// **'Export as ZIP'**
  String get actionExportZip;

  /// Delete a custom or smart playlist (danger).
  ///
  /// In en, this message translates to:
  /// **'Delete playlist'**
  String get actionDeletePlaylist;

  /// Pick an artist picture (GAP-B3).
  ///
  /// In en, this message translates to:
  /// **'Change picture…'**
  String get actionChangePicture;

  /// Reset an artist picture to the letter tile (GAP-B3).
  ///
  /// In en, this message translates to:
  /// **'Reset picture'**
  String get actionResetPicture;

  /// Clear the queue while the current track keeps playing (UX_SPEC §7.1, §10.4).
  ///
  /// In en, this message translates to:
  /// **'Clear queue'**
  String get actionClearQueue;

  /// The single action of an undoable snackbar (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'Undo'**
  String get snackUndo;

  /// Confirmation after Add to queue (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Added to queue} other{{count} tracks added to queue}}'**
  String snackAddedToQueue(int count);

  /// Confirmation after Play next (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Plays next} other{{count} tracks play next}}'**
  String snackPlaysNext(int count);

  /// Confirmation after removing one queue row (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'Removed “{title}” from the queue'**
  String snackRemovedFromQueue(String title);

  /// Confirmation after reordering a queue row (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Moved in the queue'**
  String get snackMovedInQueue;

  /// Confirmation after clearing the queue (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'Cleared the queue'**
  String get snackClearedQueue;

  /// Confirmation after removing a track from a playlist (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'Removed from “{name}”'**
  String snackRemovedFromPlaylist(String name);

  /// Confirmation after deleting a playlist (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'Deleted “{name}”'**
  String snackDeletedPlaylist(String name);

  /// Confirmation after adding tracks to a playlist (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'Added to “{name}”'**
  String snackAddedToPlaylist(String name);

  /// Confirmation after saving the queue as a playlist (UX_SPEC §10.4).
  ///
  /// In en, this message translates to:
  /// **'Saved “{name}”'**
  String snackSavedQueue(String name);

  /// Tooltip of the borderless title bar's minimize button (UX_SPEC §4.1).
  ///
  /// In en, this message translates to:
  /// **'Minimize'**
  String get windowMinimize;

  /// Tooltip of the borderless title bar's maximize button (UX_SPEC §4.1).
  ///
  /// In en, this message translates to:
  /// **'Maximize'**
  String get windowMaximize;

  /// Tooltip of the borderless title bar's restore button, shown while maximized.
  ///
  /// In en, this message translates to:
  /// **'Restore'**
  String get windowRestore;

  /// Tooltip of the borderless title bar's close button (UX_SPEC §4.1).
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get windowClose;

  /// Tooltip of the title-bar search field on wide windows (UX_SPEC §2.5).
  ///
  /// In en, this message translates to:
  /// **'Search (Ctrl+F)'**
  String get titleSearchTooltip;

  /// Tooltip of the Large rail's menu button while the rail is extended (UX-D2).
  ///
  /// In en, this message translates to:
  /// **'Collapse sidebar'**
  String get sidebarCollapse;

  /// Tooltip of the Large rail's menu button while the rail is collapsed (UX-D2).
  ///
  /// In en, this message translates to:
  /// **'Expand sidebar'**
  String get sidebarExpand;

  /// Tooltip of the supporting pane's close button (UX_SPEC §4.6).
  ///
  /// In en, this message translates to:
  /// **'Close pane'**
  String get paneClose;

  /// Tooltip of the player bar's queue button (UX_SPEC §2.4, §9.2).
  ///
  /// In en, this message translates to:
  /// **'Up next (Q)'**
  String get playerQueueTooltip;

  /// Tooltip of the player bar's lyrics button (UX_SPEC §2.4, §9.2).
  ///
  /// In en, this message translates to:
  /// **'Lyrics (L)'**
  String get playerLyricsTooltip;

  /// Tooltip of the player bar's mute button while muted.
  ///
  /// In en, this message translates to:
  /// **'Unmute'**
  String get playerUnmute;

  /// Tooltip of the player bar's output / bit-perfect chip (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'Audio output'**
  String get outputChipTooltip;

  /// Output chip text for a bit-perfect stream (UX_SPEC §2.4): source bit depth / rate in kHz.
  ///
  /// In en, this message translates to:
  /// **'Bit-perfect · {bits}/{rate}'**
  String outputBitPerfect(int bits, String rate);

  /// Output chip text for a lossy source decoded straight to the card (direct, not bit-perfect).
  ///
  /// In en, this message translates to:
  /// **'Direct · {bits}/{rate}'**
  String outputDirect(int bits, String rate);

  /// Output chip text when the stream's bit depth or rate is unknown.
  ///
  /// In en, this message translates to:
  /// **'Bit-perfect'**
  String get outputBitPerfectPlain;

  /// Output chip text for direct output when the stream's bit depth or rate is unknown.
  ///
  /// In en, this message translates to:
  /// **'Direct'**
  String get outputDirectPlain;

  /// Output chip text when the signal is changed before it reaches the device (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'Not bit-perfect'**
  String get outputNotBitPerfect;

  /// Tooltip of the output chip in the not-bit-perfect state (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'Azurose changes the signal before it reaches the device.'**
  String get outputNotBitPerfectHint;

  /// Output chip text for the shared (system mixer) output (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'Shared output'**
  String get outputShared;

  /// Mini-player artist line while a bit-perfect stream plays (UX_SPEC §2.4).
  ///
  /// In en, this message translates to:
  /// **'{artist} · Bit-perfect'**
  String playerArtistBitPerfect(String artist);

  /// Mini-player artist line while a lossy source plays direct (never labelled bit-perfect).
  ///
  /// In en, this message translates to:
  /// **'{artist} · Direct'**
  String playerArtistDirect(String artist);

  /// Shared cancel button label (UX_SPEC §10.1: buttons name the result; Cancel pairs with an action).
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get commonCancel;

  /// Hint text of the settings search field at the top of Settings (UX_SPEC §4.8 S13).
  ///
  /// In en, this message translates to:
  /// **'Search settings'**
  String get settingsSearchHint;

  /// Prefix above a settings search result row naming its group and setting (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'{group} · {title}'**
  String settingsSearchResultPrefix(String group, String title);

  /// Tooltip of the settings search field's clear button.
  ///
  /// In en, this message translates to:
  /// **'Clear search'**
  String get settingsClearSearch;

  /// Empty state of settings search when no row matches (UX_SPEC §8.1 S13).
  ///
  /// In en, this message translates to:
  /// **'No settings match “{query}”'**
  String settingsSearchNoResults(String query);

  /// Snackbar shown when a settings save fails (UX_SPEC §8.1 S13: save failed).
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t save settings.'**
  String get settingsSaveFailed;

  /// Error state title when the settings read fails (UX_SPEC §8.1 S13).
  ///
  /// In en, this message translates to:
  /// **'Can\'t read your settings'**
  String get settingsLoadFailed;

  /// Error state body when the settings read fails: what happened, then what to do (UX_SPEC §8.2).
  ///
  /// In en, this message translates to:
  /// **'Try again. If it keeps happening, restart Azurose.'**
  String get settingsLoadFailedHint;

  /// Settings group 1 title: ReplayGain and crossfade (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Playback'**
  String get settingsGroupPlayback;

  /// One-line summary of the Playback group shown in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Crossfade, ReplayGain'**
  String get settingsGroupPlaybackSummary;

  /// Settings group 2 title: output device and direct output (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Audio output'**
  String get settingsGroupAudioOutput;

  /// One-line summary of the Audio output group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Output device, bit-perfect'**
  String get settingsGroupAudioOutputSummary;

  /// Settings group 3 title: the parametric equalizer page (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Equalizer'**
  String get settingsGroupEqualizer;

  /// One-line summary of the Equalizer group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Parametric EQ and profiles'**
  String get settingsGroupEqualizerSummary;

  /// Settings group 4 title: library folders and scanning (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Library'**
  String get settingsGroupLibrary;

  /// One-line summary of the Library group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Folders, scanning'**
  String get settingsGroupLibrarySummary;

  /// Settings group 5 title: theme and window chrome (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Appearance'**
  String get settingsGroupAppearance;

  /// One-line summary of the Appearance group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Theme, accent, animations'**
  String get settingsGroupAppearanceSummary;

  /// Settings group 6 title: artwork, artist picture and lyrics providers (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Online sources'**
  String get settingsGroupOnline;

  /// One-line summary of the Online sources group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Artwork, artist pictures, lyrics'**
  String get settingsGroupOnlineSummary;

  /// Settings group 7 title: tray and Discord (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Integrations'**
  String get settingsGroupIntegrations;

  /// One-line summary of the Integrations group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Tray, Discord'**
  String get settingsGroupIntegrationsSummary;

  /// Settings group 8 title: listening history tools (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'History and recaps'**
  String get settingsGroupHistory;

  /// One-line summary of the History and recaps group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Listening history, recaps'**
  String get settingsGroupHistorySummary;

  /// Settings group 9 title: backup export and import (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Backup and restore'**
  String get settingsGroupBackup;

  /// One-line summary of the Backup and restore group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Backup, playlist import and export'**
  String get settingsGroupBackupSummary;

  /// Settings group 10 title: graphics and platform options (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Advanced'**
  String get settingsGroupAdvanced;

  /// One-line summary of the Advanced group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Graphics, battery'**
  String get settingsGroupAdvancedSummary;

  /// Settings group 11 title: version, licenses and shortcuts (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'About'**
  String get settingsGroupAbout;

  /// One-line summary of the About group in the compact settings index (UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Version, licenses, shortcuts'**
  String get settingsGroupAboutSummary;

  /// Playback setting label: the ReplayGain mode (UX_SPEC §6.2 group 1).
  ///
  /// In en, this message translates to:
  /// **'ReplayGain'**
  String get settingsReplayGain;

  /// One-line description of the ReplayGain setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Match loudness between tracks.'**
  String get settingsReplayGainDescription;

  /// ReplayGain segmented option: no loudness matching.
  ///
  /// In en, this message translates to:
  /// **'Off'**
  String get settingsReplayGainOff;

  /// ReplayGain segmented option: match loudness per track.
  ///
  /// In en, this message translates to:
  /// **'Track'**
  String get settingsReplayGainTrack;

  /// ReplayGain segmented option: match loudness per album.
  ///
  /// In en, this message translates to:
  /// **'Album'**
  String get settingsReplayGainAlbum;

  /// Playback setting label: fade duration between tracks (UX_SPEC §6.2 group 1).
  ///
  /// In en, this message translates to:
  /// **'Crossfade'**
  String get settingsCrossfade;

  /// One-line description of the crossfade setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Fade between tracks. Skipped inside an album.'**
  String get settingsCrossfadeDescription;

  /// Subtitle of the disabled crossfade control while direct output is active (UX_SPEC §6.2 group 1).
  ///
  /// In en, this message translates to:
  /// **'Not available with direct output.'**
  String get settingsCrossfadeDirectHint;

  /// Crossfade segment and menu label for no fade.
  ///
  /// In en, this message translates to:
  /// **'Off'**
  String get settingsCrossfadeOff;

  /// Error state title when the PEQ profiles cannot be read (UX_SPEC §8.1 S13).
  ///
  /// In en, this message translates to:
  /// **'Can\'t read the equalizer'**
  String get settingsPeqLoadFailed;

  /// Crossfade segment or menu label for a non-zero fade length.
  ///
  /// In en, this message translates to:
  /// **'{seconds} s'**
  String settingsCrossfadeValue(int seconds);

  /// Playback setting label: automatic ReplayGain scanning (UX_SPEC §6.2 group 1).
  ///
  /// In en, this message translates to:
  /// **'Scan ReplayGain automatically'**
  String get settingsAutoReplayGain;

  /// One-line description of the automatic ReplayGain scan setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Write ReplayGain tags when tracks are added or updated.'**
  String get settingsAutoReplayGainDescription;

  /// Playback action: start a library-wide ReplayGain scan (UX_SPEC §6.2 group 1).
  ///
  /// In en, this message translates to:
  /// **'Scan ReplayGain now'**
  String get settingsScanReplayGainNow;

  /// One-line description of the Scan ReplayGain now action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Measure the loudness of every track and write the tags.'**
  String get settingsScanReplayGainNowDescription;

  /// Audio output setting label: the playback device (UX_SPEC §6.2 group 2).
  ///
  /// In en, this message translates to:
  /// **'Output device'**
  String get settingsOutputDevice;

  /// One-line description of the output device setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Where sound is played.'**
  String get settingsOutputDeviceDescription;

  /// Output device entry for the system default shared output (UX_SPEC §6.2 group 2).
  ///
  /// In en, this message translates to:
  /// **'System default (shared)'**
  String get settingsOutputSystemDefault;

  /// Tag appended to direct output device names that can play bit-perfect (UX_SPEC §6.2 group 2).
  ///
  /// In en, this message translates to:
  /// **'Bit-perfect'**
  String get settingsOutputBitPerfectTag;

  /// Button that re-queries the available output devices (UX_SPEC §6.2 group 2).
  ///
  /// In en, this message translates to:
  /// **'Refresh'**
  String get settingsRefreshDevices;

  /// Audio output setting label: how system volume keys behave with a direct device (UX_SPEC §6.2 group 2).
  ///
  /// In en, this message translates to:
  /// **'Volume keys with direct output'**
  String get settingsDirectVolumeBridge;

  /// One-line description of the direct volume bridge setting: the ALSA and PipeWire explanation (UX_SPEC §6.2 group 2, §10.5).
  ///
  /// In en, this message translates to:
  /// **'System volume keys control a direct ALSA device through a PipeWire bridge.'**
  String get settingsDirectVolumeBridgeDescription;

  /// Direct volume bridge option: expose a temporary PipeWire sink while a direct ALSA device plays.
  ///
  /// In en, this message translates to:
  /// **'PipeWire bridge'**
  String get settingsDirectVolumeBridgeVirtualSink;

  /// Direct volume bridge option: only Azurose's own volume knob and the DAC's buttons.
  ///
  /// In en, this message translates to:
  /// **'Hardware mixer only'**
  String get settingsDirectVolumeBridgeHardwareOnly;

  /// Equalizer page title and switch label: the parametric EQ on/off (UX_SPEC §6.2 group 3).
  ///
  /// In en, this message translates to:
  /// **'Equalizer'**
  String get settingsEqualizer;

  /// One-line description of the equalizer switch (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Adjust sound by frequency.'**
  String get settingsEqualizerDescription;

  /// Equalizer profile picker label (UX_SPEC §6.2 group 3).
  ///
  /// In en, this message translates to:
  /// **'Profile'**
  String get settingsPeqProfile;

  /// Equalizer action: save the current bands under a profile name (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Save as…'**
  String get settingsPeqSaveAs;

  /// Label of the text field that names a profile being saved (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Profile name'**
  String get settingsPeqProfileName;

  /// Equalizer action: import a profile from an APO or AutoEQ file (UX_SPEC §6.2 group 3).
  ///
  /// In en, this message translates to:
  /// **'Import…'**
  String get settingsPeqImport;

  /// Equalizer action: export the current profile as an APO file (UX_SPEC §6.2 group 3).
  ///
  /// In en, this message translates to:
  /// **'Export…'**
  String get settingsPeqExport;

  /// Equalizer action: reset the editor bands to the flat profile (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get settingsPeqReset;

  /// Equalizer action: delete the named profile (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get settingsPeqDelete;

  /// Equalizer slider label: the preamp gain before the bands (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Preamp'**
  String get settingsPeqPreamp;

  /// Equalizer switch label: compute the preamp from the bands (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Auto preamp'**
  String get settingsPeqAutoPreamp;

  /// One-line description of the auto preamp switch (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Set the preamp from the strongest band boost.'**
  String get settingsPeqAutoPreampDescription;

  /// Numbered band heading in the PEQ editor table (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Band {number}'**
  String settingsPeqBand(int number);

  /// Band column heading: the filter type (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Type'**
  String get settingsPeqType;

  /// Band column heading: the center frequency (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Frequency'**
  String get settingsPeqFrequency;

  /// Band column heading: the gain in decibels (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Gain'**
  String get settingsPeqGain;

  /// Band column heading: the Q factor (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Q'**
  String get settingsPeqQ;

  /// Equalizer action: add a band to the profile (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Add band'**
  String get settingsPeqAddBand;

  /// Tooltip of a band's remove button in the PEQ editor (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Remove band'**
  String get settingsPeqRemoveBand;

  /// Semantics label of a band's on/off switch in the PEQ editor.
  ///
  /// In en, this message translates to:
  /// **'Enable band'**
  String get settingsPeqEnableBand;

  /// PEQ filter type: peaking filter (core PeqFilterType::Pk).
  ///
  /// In en, this message translates to:
  /// **'Peaking'**
  String get settingsPeqFilterPk;

  /// PEQ filter type: low shelf filter (core PeqFilterType::Lsq).
  ///
  /// In en, this message translates to:
  /// **'Low shelf'**
  String get settingsPeqFilterLsq;

  /// PEQ filter type: high shelf filter (core PeqFilterType::Hsq).
  ///
  /// In en, this message translates to:
  /// **'High shelf'**
  String get settingsPeqFilterHsq;

  /// PEQ filter type: low pass filter (core PeqFilterType::Lp).
  ///
  /// In en, this message translates to:
  /// **'Low pass'**
  String get settingsPeqFilterLp;

  /// PEQ filter type: high pass filter (core PeqFilterType::Hp).
  ///
  /// In en, this message translates to:
  /// **'High pass'**
  String get settingsPeqFilterHp;

  /// Semantics label of the PEQ response graph drawn from the Rust curve points (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Equalizer response graph'**
  String get settingsPeqGraphLabel;

  /// Title of the notice shown in the equalizer while bit-perfect (direct) output is active (D-28).
  ///
  /// In en, this message translates to:
  /// **'Equalizer bypassed by bit-perfect output'**
  String get settingsPeqDirectOutputNotice;

  /// One-sentence explanation under the bit-perfect notice in the equalizer: direct output bypasses the equalizer and the stored profile is kept (D-28).
  ///
  /// In en, this message translates to:
  /// **'Direct output plays the signal unchanged, so equalizer edits have no effect. Your saved profile is kept.'**
  String get settingsPeqDirectOutputHint;

  /// Label of the path text field in the interim file path dialog (no picker plugin yet).
  ///
  /// In en, this message translates to:
  /// **'File path'**
  String get settingsFilePath;

  /// Library setting label: the folders Azurose scans (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Library folders'**
  String get settingsLibraryFolders;

  /// One-line description of the library folders list (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Folders Azurose scans for music.'**
  String get settingsLibraryFoldersDescription;

  /// Library action: add folders to scan (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Add folders…'**
  String get settingsAddFolders;

  /// Library action: add audio files to the library (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Add files…'**
  String get settingsAddFiles;

  /// Tooltip of a library folder row's remove button (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Remove folder'**
  String get settingsRemoveFolder;

  /// Library setting label: watch folders for file changes (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Watch folders for changes'**
  String get settingsWatchFolders;

  /// One-line description of the folder watching setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Scan again when files in these folders change.'**
  String get settingsWatchFoldersDescription;

  /// Library setting label: scan on startup (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Scan on startup'**
  String get settingsScanOnStartup;

  /// One-line description of the scan on startup setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Scan the library every time Azurose starts.'**
  String get settingsScanOnStartupDescription;

  /// Library action: rescan every library folder (UX_SPEC §6.2 group 4, F5).
  ///
  /// In en, this message translates to:
  /// **'Rescan library'**
  String get settingsRescanLibrary;

  /// One-line description of the rescan action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Scan every library folder again.'**
  String get settingsRescanLibraryDescription;

  /// Library action: stop a running scan (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Cancel scan'**
  String get settingsCancelScan;

  /// Library action: prune tracks whose files are gone (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Remove missing tracks…'**
  String get settingsRemoveMissingTracks;

  /// Subtitle of the disabled remove-missing-tracks action before any scan reported missing files (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Available after a scan finds missing tracks.'**
  String get settingsRemoveMissingTracksHint;

  /// Appearance setting label: the color scheme preference (UX_SPEC §6.2 group 5).
  ///
  /// In en, this message translates to:
  /// **'Theme'**
  String get settingsTheme;

  /// One-line description of the theme setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Light or dark colors, or follow the system.'**
  String get settingsThemeDescription;

  /// Theme option: follow the desktop's color scheme preference.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get settingsThemeSystem;

  /// Theme option: light colors.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get settingsThemeLight;

  /// Theme option: dark colors.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get settingsThemeDark;

  /// Appearance setting label: derive the accent color from the playing cover (UX_SPEC §6.2 group 5).
  ///
  /// In en, this message translates to:
  /// **'Use the cover\'s color'**
  String get settingsAccentFromCover;

  /// One-line description of the accent-from-cover setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Tint the app from the current album cover.'**
  String get settingsAccentFromCoverDescription;

  /// Appearance setting label: interface animations (UX_SPEC §6.2 group 5).
  ///
  /// In en, this message translates to:
  /// **'Animations'**
  String get settingsEnableAnimations;

  /// One-line description of the animations setting (UX_SPEC §6.2 group 5).
  ///
  /// In en, this message translates to:
  /// **'Also follows your system\'s reduce-motion setting.'**
  String get settingsEnableAnimationsDescription;

  /// Appearance setting label: minimize, maximize and close buttons (UX_SPEC §6.2 group 5).
  ///
  /// In en, this message translates to:
  /// **'Show window buttons'**
  String get settingsShowTitlebar;

  /// One-line description of the window buttons setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Minimize, maximize and close buttons in the title bar.'**
  String get settingsShowTitlebarDescription;

  /// Online sources subheading: which services may supply album covers (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Album artwork'**
  String get settingsArtworkProviders;

  /// One-line description above the album artwork provider switches (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Azurose can fetch missing album covers from these services.'**
  String get settingsArtworkProvidersDescription;

  /// Album artwork provider switch: iTunes artwork (proper noun).
  ///
  /// In en, this message translates to:
  /// **'iTunes'**
  String get settingsArtworkItunes;

  /// Album artwork provider switch: Deezer artwork (proper noun).
  ///
  /// In en, this message translates to:
  /// **'Deezer'**
  String get settingsArtworkDeezer;

  /// Album artwork provider switch: MusicBrainz cover art (proper noun).
  ///
  /// In en, this message translates to:
  /// **'MusicBrainz'**
  String get settingsArtworkMusicbrainz;

  /// Album artwork provider switch: Discogs artwork (proper noun).
  ///
  /// In en, this message translates to:
  /// **'Discogs'**
  String get settingsArtworkDiscogs;

  /// Online sources action: drop cached covers and extract them from the files again (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Resync covers'**
  String get settingsResyncCovers;

  /// One-line description of the resync covers action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Drop cached covers and extract them again from the files.'**
  String get settingsResyncCoversDescription;

  /// Online sources subheading: which services may supply artist photos (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Artist pictures'**
  String get settingsArtistPictures;

  /// One-line description above the artist picture provider switches (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Azurose can fetch artist photos from these services.'**
  String get settingsArtistPicturesDescription;

  /// Artist picture provider switch: Deezer artist images (proper noun).
  ///
  /// In en, this message translates to:
  /// **'Deezer'**
  String get settingsArtistDeezer;

  /// Artist picture provider switch: NetEase artist images (proper noun).
  ///
  /// In en, this message translates to:
  /// **'NetEase'**
  String get settingsArtistNetease;

  /// Artist picture provider switch: TheAudioDB artist images (proper noun).
  ///
  /// In en, this message translates to:
  /// **'TheAudioDB'**
  String get settingsArtistTheaudiodb;

  /// Artist picture provider switch: fanart.tv artist images (proper noun).
  ///
  /// In en, this message translates to:
  /// **'fanart.tv'**
  String get settingsArtistFanart;

  /// Artist picture provider switch: Discogs artist images (proper noun).
  ///
  /// In en, this message translates to:
  /// **'Discogs'**
  String get settingsArtistDiscogs;

  /// Online sources action: forget fetched artist photos and look them up again (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Refresh artist pictures'**
  String get settingsRefreshArtistPictures;

  /// One-line description of the refresh artist pictures action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Forget fetched artist photos and look them up again. Your own pictures stay.'**
  String get settingsRefreshArtistPicturesDescription;

  /// Online sources subheading: which services may supply lyrics (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Lyrics'**
  String get settingsLyricsProviders;

  /// One-line description above the lyrics provider switches (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Azurose can fetch lyrics from these services.'**
  String get settingsLyricsProvidersDescription;

  /// Lyrics provider switch: LRCLIB (proper noun).
  ///
  /// In en, this message translates to:
  /// **'LRCLIB'**
  String get settingsLyricsLrclib;

  /// Lyrics provider switch: NetEase lyrics (proper noun).
  ///
  /// In en, this message translates to:
  /// **'NetEase'**
  String get settingsLyricsNetease;

  /// Lyrics provider switch: Kugou lyrics (proper noun).
  ///
  /// In en, this message translates to:
  /// **'Kugou'**
  String get settingsLyricsKugou;

  /// Lyrics provider switch: Lyrics.ovh (proper noun).
  ///
  /// In en, this message translates to:
  /// **'Lyrics.ovh'**
  String get settingsLyricsOvh;

  /// Online sources expander title: service API keys (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'API keys'**
  String get settingsApiKeys;

  /// One-line description of the API keys expander (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Your own keys are optional where a built-in key exists.'**
  String get settingsApiKeysDescription;

  /// API key field label: the Discogs access token.
  ///
  /// In en, this message translates to:
  /// **'Discogs token'**
  String get settingsDiscogsToken;

  /// API key field label: the user's TheAudioDB key.
  ///
  /// In en, this message translates to:
  /// **'TheAudioDB key'**
  String get settingsTheaudiodbKey;

  /// API key field label: the user's fanart.tv key.
  ///
  /// In en, this message translates to:
  /// **'fanart.tv key'**
  String get settingsFanartKey;

  /// Helper text under an API key field holding a user value (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Using your key'**
  String get settingsKeyUsingYours;

  /// Helper text under a blank API key field whose provider ships a built-in key (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Using the built-in key'**
  String get settingsKeyUsingBuiltin;

  /// Helper text under a blank API key field with no built-in key (UX_SPEC §6.2 group 6).
  ///
  /// In en, this message translates to:
  /// **'Needs a key'**
  String get settingsKeyNeedsKey;

  /// Integrations setting label: the system tray icon (UX_SPEC §6.2 group 7).
  ///
  /// In en, this message translates to:
  /// **'Show a tray icon'**
  String get settingsEnableTray;

  /// One-line description of the tray icon setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Keep Azurose one click away in the system tray.'**
  String get settingsEnableTrayDescription;

  /// Integrations setting label: what closing the window does (UX_SPEC §6.2 group 7).
  ///
  /// In en, this message translates to:
  /// **'When closing the window'**
  String get settingsMinimizeToTray;

  /// One-line description of the close behavior setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'What happens when you close the window.'**
  String get settingsMinimizeToTrayDescription;

  /// Close behavior option: ask the first time the window closes.
  ///
  /// In en, this message translates to:
  /// **'Ask'**
  String get settingsCloseAsk;

  /// Close behavior option: hide to the tray and keep playing.
  ///
  /// In en, this message translates to:
  /// **'Minimize to tray'**
  String get settingsCloseMinimizeToTray;

  /// Close behavior option: quit the app.
  ///
  /// In en, this message translates to:
  /// **'Quit'**
  String get settingsCloseQuit;

  /// Title of the first-close prompt (UX_SPEC overlay O11, legacy wording).
  ///
  /// In en, this message translates to:
  /// **'Background play'**
  String get closePromptTitle;

  /// Body of the first-close prompt (UX_SPEC overlay O11, legacy wording).
  ///
  /// In en, this message translates to:
  /// **'Keep music playing in the background? If you choose Minimize, the player will stay active in your system tray when closed. You can toggle this setting anytime from the tray icon right-click menu.'**
  String get closePromptBody;

  /// Checkbox of the first-close prompt: persist the chosen close behavior.
  ///
  /// In en, this message translates to:
  /// **'Remember my choice'**
  String get closePromptRemember;

  /// Minimize button of the first-close prompt.
  ///
  /// In en, this message translates to:
  /// **'Minimize'**
  String get closePromptMinimize;

  /// Quit button of the first-close prompt.
  ///
  /// In en, this message translates to:
  /// **'Quit'**
  String get closePromptQuit;

  /// Snackbar when the native file picker fails for a reason other than being unavailable (WP5.8 review r1).
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t open the file picker.'**
  String get settingsPickerFailed;

  /// Integrations setting label: Discord rich presence (UX_SPEC §6.2 group 7).
  ///
  /// In en, this message translates to:
  /// **'Show what I\'m playing on Discord'**
  String get settingsEnableDiscordRpc;

  /// One-line description of the Discord presence setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Share the current track with Discord.'**
  String get settingsEnableDiscordRpcDescription;

  /// Subtitle of the Discord switch while rich presence is connected.
  ///
  /// In en, this message translates to:
  /// **'Connected to Discord.'**
  String get settingsDiscordConnected;

  /// Subtitle of the Discord switch while Discord is not reachable yet.
  ///
  /// In en, this message translates to:
  /// **'Waiting for Discord.'**
  String get settingsDiscordWaiting;

  /// Subtitle of the Discord switch after Discord rejected the connection.
  ///
  /// In en, this message translates to:
  /// **'Discord rejected the connection.'**
  String get settingsDiscordRejected;

  /// Integrations setting label: album covers in Discord presence (UX_SPEC §6.2 group 7).
  ///
  /// In en, this message translates to:
  /// **'Show album covers on Discord'**
  String get settingsDiscordFetchArtwork;

  /// One-line description of the Discord artwork setting (UX_SPEC §6.2 group 7).
  ///
  /// In en, this message translates to:
  /// **'Uses the artwork providers in Online sources.'**
  String get settingsDiscordFetchArtworkDescription;

  /// History setting label: record listening history (UX_SPEC §6.2 group 8).
  ///
  /// In en, this message translates to:
  /// **'Keep listening history'**
  String get settingsListeningStats;

  /// One-line description of the listening history setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Record what you listen to for stats and recaps.'**
  String get settingsListeningStatsDescription;

  /// History setting label: automatic recap cards (UX_SPEC §6.2 group 8).
  ///
  /// In en, this message translates to:
  /// **'Show monthly and yearly recaps'**
  String get settingsRecapPopups;

  /// One-line description of the recap popups setting (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Show a recap when one is due.'**
  String get settingsRecapPopupsDescription;

  /// Subtitle of the recap popups switch while listening history is off (UX_SPEC §6.2 group 8).
  ///
  /// In en, this message translates to:
  /// **'Turn on listening history first.'**
  String get settingsRecapPopupsDisabledHint;

  /// History action: import listening history from a file (UX_SPEC §6.2 group 8).
  ///
  /// In en, this message translates to:
  /// **'Import history…'**
  String get settingsImportHistory;

  /// One-line description of the import history action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Merge listening history from a JSONL or CSV file.'**
  String get settingsImportHistoryDescription;

  /// History action: save the listening history to a file (UX_SPEC §6.2 group 8).
  ///
  /// In en, this message translates to:
  /// **'Export history…'**
  String get settingsExportHistory;

  /// One-line description of the export history action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Save your listening history to a file.'**
  String get settingsExportHistoryDescription;

  /// History action: delete all recorded listens (UX_SPEC §6.2 group 8, confirms first).
  ///
  /// In en, this message translates to:
  /// **'Clear history…'**
  String get settingsClearHistory;

  /// One-line description of the clear history action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Delete all recorded listens.'**
  String get settingsClearHistoryDescription;

  /// Title of the clear-history confirmation dialog (UX_SPEC §8.3).
  ///
  /// In en, this message translates to:
  /// **'Clear listening history?'**
  String get settingsClearHistoryTitle;

  /// Body of the clear-history confirmation: irreversible data loss (UX_SPEC §8.3).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{This deletes all recorded listens. Export first if you want a copy.} =1{This deletes your 1 recorded listen. Export first if you want a copy.} other{This deletes all {count} recorded listens. Export first if you want a copy.}}'**
  String settingsClearHistoryBody(int count);

  /// Output device entry label for a direct (bit-perfect capable) device (UX_SPEC §6.2 group 2).
  ///
  /// In en, this message translates to:
  /// **'{label} · Bit-perfect'**
  String settingsOutputBitPerfectDevice(String label);

  /// Preamp or band gain value with its unit, formatted by the caller with intl.
  ///
  /// In en, this message translates to:
  /// **'{value} dB'**
  String settingsPeqDecibels(String value);

  /// Band frequency value with its unit, formatted by the caller with intl.
  ///
  /// In en, this message translates to:
  /// **'{value} Hz'**
  String settingsPeqHertz(String value);

  /// Confirm action of the clear-history dialog (UX_SPEC §8.3).
  ///
  /// In en, this message translates to:
  /// **'Delete history'**
  String get settingsDeleteHistory;

  /// Label of the export format dropdown in the history export dialog.
  ///
  /// In en, this message translates to:
  /// **'Format'**
  String get settingsHistoryFormat;

  /// History export format option: one JSON object per line.
  ///
  /// In en, this message translates to:
  /// **'JSON Lines (.jsonl)'**
  String get settingsHistoryFormatJsonl;

  /// History export format option: comma-separated values.
  ///
  /// In en, this message translates to:
  /// **'CSV (.csv)'**
  String get settingsHistoryFormatCsv;

  /// Backup action: write a full backup ZIP (UX_SPEC §6.2 group 9).
  ///
  /// In en, this message translates to:
  /// **'Export backup…'**
  String get settingsExportBackup;

  /// One-line description of the export backup action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Save playlists, favorites, settings and listening history to one file.'**
  String get settingsExportBackupDescription;

  /// Backup action: import a backup ZIP or a playlist file (UX_SPEC §6.2 group 9, one entry).
  ///
  /// In en, this message translates to:
  /// **'Import backup or playlist…'**
  String get settingsImportBackup;

  /// One-line description of the import backup action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Add a backup ZIP or a playlist file (M3U8).'**
  String get settingsImportBackupDescription;

  /// Snackbar when the import path is neither a ZIP backup nor an M3U8 playlist (UX_SPEC §6.2 group 9).
  ///
  /// In en, this message translates to:
  /// **'Azurose can\'t import that file.'**
  String get settingsImportUnsupportedFile;

  /// Advanced setting label: which GPU the window uses (UX_SPEC §6.2 group 10).
  ///
  /// In en, this message translates to:
  /// **'Graphics processor'**
  String get settingsGpuPreference;

  /// Graphics processor option: pin rendering to the integrated GPU.
  ///
  /// In en, this message translates to:
  /// **'Integrated GPU'**
  String get settingsGpuIntegrated;

  /// Graphics processor option: prefer the discrete GPU.
  ///
  /// In en, this message translates to:
  /// **'Discrete GPU'**
  String get settingsGpuDiscrete;

  /// Subtitle suffix note for restart-bound settings (UX_SPEC §4.8).
  ///
  /// In en, this message translates to:
  /// **'Applies after restart.'**
  String get settingsAppliesAfterRestart;

  /// Advanced setting label: the windowing backend (UX_SPEC §6.2 group 10).
  ///
  /// In en, this message translates to:
  /// **'Display backend'**
  String get settingsDisplayBackend;

  /// Display backend option: choose automatically.
  ///
  /// In en, this message translates to:
  /// **'Automatic'**
  String get settingsDisplayAuto;

  /// Display backend option: native Wayland (proper noun).
  ///
  /// In en, this message translates to:
  /// **'Wayland'**
  String get settingsDisplayWayland;

  /// Display backend option: X11 (proper noun).
  ///
  /// In en, this message translates to:
  /// **'X11'**
  String get settingsDisplayX11;

  /// About row: the app version, from the single version source (UX_SPEC §6.2 group 11).
  ///
  /// In en, this message translates to:
  /// **'Version {version}'**
  String settingsAboutVersion(String version);

  /// About row title: the app license (UX_SPEC §6.2 group 11).
  ///
  /// In en, this message translates to:
  /// **'License'**
  String get settingsAboutLicense;

  /// About row value: the license identifier.
  ///
  /// In en, this message translates to:
  /// **'EUPL-1.2'**
  String get settingsAboutLicenseValue;

  /// About action: open the official licenses page (UX_SPEC §6.2 group 11).
  ///
  /// In en, this message translates to:
  /// **'Open source licenses'**
  String get settingsOpenSourceLicenses;

  /// One-line description of the licenses action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Licenses of the software Azurose uses.'**
  String get settingsOpenSourceLicensesDescription;

  /// About row title: the project home (UX_SPEC §6.2 group 11).
  ///
  /// In en, this message translates to:
  /// **'Project'**
  String get settingsProject;

  /// About row value: the public repository path.
  ///
  /// In en, this message translates to:
  /// **'github.com/Okarin2507/azurose'**
  String get settingsProjectUrl;

  /// About row title: the keyboard shortcut table (UX_SPEC §6.2 group 11, §9).
  ///
  /// In en, this message translates to:
  /// **'Keyboard shortcuts'**
  String get settingsKeyboardShortcuts;

  /// One-line description of the shortcuts table (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Keys for playing, navigating and editing.'**
  String get settingsKeyboardShortcutsDescription;

  /// Keyboard shortcuts table section heading: global keys (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Global'**
  String get settingsShortcutsGlobal;

  /// Keyboard shortcuts table section heading: transport keys (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Playback'**
  String get settingsShortcutsPlayback;

  /// Keyboard shortcuts table section heading: list, grid and search keys (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Lists and search'**
  String get settingsShortcutsLists;

  /// Shortcuts table row: toggle playback (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Play or pause'**
  String get settingsShortcutPlayPause;

  /// Shortcuts table row: previous track (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Previous track'**
  String get settingsShortcutPreviousTrack;

  /// Shortcuts table row: next track (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Next track'**
  String get settingsShortcutNextTrack;

  /// Shortcuts table row: seek back (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Seek back 10 seconds'**
  String get settingsShortcutSeekBack;

  /// Shortcuts table row: seek forward (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Seek forward 10 seconds'**
  String get settingsShortcutSeekForward;

  /// Shortcuts table row: volume up (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Volume up'**
  String get settingsShortcutVolumeUp;

  /// Shortcuts table row: volume down (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Volume down'**
  String get settingsShortcutVolumeDown;

  /// Shortcuts table row: both volume directions on plain and chorded keys (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Volume up / down'**
  String get settingsShortcutVolumeUpDown;

  /// Shortcuts table row: F6 cycles title bar, navigation, content, pane and player bar (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Move focus between regions'**
  String get settingsShortcutFocusRegions;

  /// Shortcuts table row: mute toggle (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Mute'**
  String get settingsShortcutMute;

  /// Shortcuts table row: shuffle toggle (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Shuffle'**
  String get settingsShortcutShuffle;

  /// Shortcuts table row: cycle repeat (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Repeat'**
  String get settingsShortcutRepeat;

  /// Shortcuts table row: focus the search field (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Focus search'**
  String get settingsShortcutFocusSearch;

  /// Shortcuts table row: open the Library destination (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Go to Library'**
  String get settingsShortcutGoLibrary;

  /// Shortcuts table row: open the Playlists destination (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Go to Playlists'**
  String get settingsShortcutGoPlaylists;

  /// Shortcuts table row: open the Search destination (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Go to Search'**
  String get settingsShortcutGoSearch;

  /// Shortcuts table row: open the Stats destination (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Go to Stats'**
  String get settingsShortcutGoStats;

  /// Shortcuts table row: open the Settings destination (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Go to Settings'**
  String get settingsShortcutGoSettings;

  /// Shortcuts table row naming the three Library tabs in order (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Library tab: {albums}, {artists}, {tracks}'**
  String settingsShortcutLibraryTabs(
    String albums,
    String artists,
    String tracks,
  );

  /// Shortcuts table row: switch the Library tab to Albums (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Library tab: Albums'**
  String get settingsShortcutLibraryAlbums;

  /// Shortcuts table row: switch the Library tab to Artists (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Library tab: Artists'**
  String get settingsShortcutLibraryArtists;

  /// Shortcuts table row: switch the Library tab to Tracks (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Library tab: Tracks'**
  String get settingsShortcutLibraryTracks;

  /// Shortcuts table row: toggle the Up next pane (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Toggle the Up next pane'**
  String get settingsShortcutToggleQueuePane;

  /// Shortcuts table row: toggle the lyrics pane (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Toggle the lyrics pane'**
  String get settingsShortcutToggleLyricsPane;

  /// Shortcuts table row: toggle the full player (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Toggle the full player'**
  String get settingsShortcutToggleFullPlayer;

  /// Shortcuts table row: toggle the mini-player window (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Toggle the mini player'**
  String get settingsShortcutToggleMiniPlayer;

  /// Shortcuts table row: rescan the library (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Rescan the library'**
  String get settingsShortcutRescanLibrary;

  /// Shortcuts table row: open this shortcuts reference (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Show keyboard shortcuts'**
  String get settingsShortcutShortcutsSheet;

  /// Shortcuts table row: quit the app (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Quit'**
  String get settingsShortcutQuit;

  /// Shortcuts table row: the one back rule (UX_SPEC §9.2, §2.3).
  ///
  /// In en, this message translates to:
  /// **'Back'**
  String get settingsShortcutBack;

  /// Shortcuts table row: undo while its snackbar shows (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Undo the last edit'**
  String get settingsShortcutUndo;

  /// Shortcuts table row: Esc closes one transient layer (UX_SPEC §9.2).
  ///
  /// In en, this message translates to:
  /// **'Close the top layer'**
  String get settingsShortcutCloseLayer;

  /// Shortcuts table row: play from a list, grid or search hit (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Play the focused item'**
  String get settingsShortcutPlayItem;

  /// Shortcuts table row: add the focused item to the queue (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Add to queue'**
  String get settingsShortcutAddToQueue;

  /// Shortcuts table row: play the focused item next (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Play next'**
  String get settingsShortcutPlayNext;

  /// Shortcuts table row: open a card or row detail (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Open the focused item'**
  String get settingsShortcutOpenItem;

  /// Shortcuts table row: toggle favorites for the focused item (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Add to or remove from favorites'**
  String get settingsShortcutAddToFavorites;

  /// Shortcuts table row: open the add-to-playlist picker (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Add to playlist'**
  String get settingsShortcutAddToPlaylist;

  /// Shortcuts table row: open the tag editor (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Edit tags'**
  String get settingsShortcutEditTags;

  /// Shortcuts table row: remove a queue or playlist item (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Remove the focused item'**
  String get settingsShortcutRemoveItem;

  /// Shortcuts table row: remove an album from the library (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Remove from the library'**
  String get settingsShortcutRemoveFromLibrary;

  /// Shortcuts table row: select every visible item (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Select all shown'**
  String get settingsShortcutSelectAll;

  /// Shortcuts table row: open the context menu on the focused item (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Open the context menu'**
  String get settingsShortcutContextMenu;

  /// Shortcuts table row joining the move-up and move-down actions with their keys (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'{up} / {down}'**
  String settingsShortcutMoveItemUpDown(String up, String down);

  /// Shortcuts table row: move a queue or playlist item up (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Move the focused item up'**
  String get settingsShortcutMoveItemUp;

  /// Shortcuts table row: move a queue or playlist item down (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Move the focused item down'**
  String get settingsShortcutMoveItemDown;

  /// Shortcuts table row: rename a playlist (UX_SPEC §9.3).
  ///
  /// In en, this message translates to:
  /// **'Rename the playlist'**
  String get settingsShortcutRenamePlaylist;

  /// Hint of the Albums tab filter field (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'Filter albums'**
  String get libraryFilterAlbumsHint;

  /// Hint of the Artists tab filter field (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'Filter artists'**
  String get libraryFilterArtistsHint;

  /// Hint of the Tracks tab filter field (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'Filter tracks'**
  String get libraryFilterTracksHint;

  /// Tooltip of the filter field's clear button.
  ///
  /// In en, this message translates to:
  /// **'Clear filter'**
  String get libraryClearFilter;

  /// Action of the no-matches state and the chip row's reset (UX_SPEC §5.5, §8.1).
  ///
  /// In en, this message translates to:
  /// **'Clear filters'**
  String get libraryClearFilters;

  /// Albums tab state when the filter matches nothing (UX_SPEC §8.1 S2 filtered).
  ///
  /// In en, this message translates to:
  /// **'No albums match these filters'**
  String get libraryNoAlbumsMatch;

  /// Artists tab state when the filter matches nothing (UX_SPEC §8.1 S2 filtered).
  ///
  /// In en, this message translates to:
  /// **'No artists match these filters'**
  String get libraryNoArtistsMatch;

  /// Tracks tab state when the filter matches nothing (UX_SPEC §8.1 S2 filtered).
  ///
  /// In en, this message translates to:
  /// **'No tracks match these filters'**
  String get libraryNoTracksMatch;

  /// Action that starts a library rescan (UX_SPEC §7.1 App).
  ///
  /// In en, this message translates to:
  /// **'Rescan library'**
  String get libraryRescan;

  /// Action of the scan banner (UX_SPEC §8.4).
  ///
  /// In en, this message translates to:
  /// **'Cancel scan'**
  String get libraryCancelScan;

  /// Scan banner while a scan runs (UX_SPEC §8.4); the phase select maps the engine's phase names (discovering/scanning/covers/replaygain) to localized words, never shown raw.
  ///
  /// In en, this message translates to:
  /// **'{phase, select, discovering {Finding files} scanning {Reading tags} covers {Finding covers} replaygain {Measuring ReplayGain} other {Scanning files}} · {scanned} of {total}'**
  String scanScanning(String phase, int scanned, int total);

  /// Scan banner after a finished scan (UX_SPEC §8.4).
  ///
  /// In en, this message translates to:
  /// **'Library up to date · {count, plural, =1{1 track} other{{count} tracks}}'**
  String scanUpToDate(int count);

  /// Scan banner after a cancelled scan (UX_SPEC §8.4).
  ///
  /// In en, this message translates to:
  /// **'Scan cancelled'**
  String get scanCancelled;

  /// Chip: liked tracks, or albums containing one (UX_SPEC §5.5 UX-D10).
  ///
  /// In en, this message translates to:
  /// **'Favorites'**
  String get libraryFilterFavorites;

  /// Chip: lossless above 16 bit or 48 kHz (UX_SPEC §5.5).
  ///
  /// In en, this message translates to:
  /// **'Hi-res'**
  String get libraryFilterHiRes;

  /// Chip: lossless codecs (UX_SPEC §5.5).
  ///
  /// In en, this message translates to:
  /// **'Lossless'**
  String get libraryFilterLossless;

  /// Chip: DSD files (UX_SPEC §5.5).
  ///
  /// In en, this message translates to:
  /// **'DSD'**
  String get libraryFilterDsd;

  /// Chip: added within the last 30 days (UX_SPEC §5.5).
  ///
  /// In en, this message translates to:
  /// **'Recently added'**
  String get libraryFilterRecentlyAdded;

  /// Sort field: when an album or track entered the library.
  ///
  /// In en, this message translates to:
  /// **'Date added'**
  String get librarySortDateAdded;

  /// Sort field: the item's name.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get librarySortName;

  /// Sort field: the artist name.
  ///
  /// In en, this message translates to:
  /// **'Artist'**
  String get librarySortArtist;

  /// Sort field: the release year.
  ///
  /// In en, this message translates to:
  /// **'Year'**
  String get librarySortYear;

  /// Sort field: when the item was last played.
  ///
  /// In en, this message translates to:
  /// **'Last played'**
  String get librarySortLastPlayed;

  /// Sort field: how often the item was played.
  ///
  /// In en, this message translates to:
  /// **'Play count'**
  String get librarySortPlayCount;

  /// Tooltip of the sort direction button while the list sorts ascending.
  ///
  /// In en, this message translates to:
  /// **'Sort ascending'**
  String get librarySortAscending;

  /// Tooltip of the sort direction button while the list sorts descending.
  ///
  /// In en, this message translates to:
  /// **'Sort descending'**
  String get librarySortDescending;

  /// Segment of the Albums view toggle (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'Grid'**
  String get libraryViewGrid;

  /// Segment of the Albums view toggle (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'List'**
  String get libraryViewList;

  /// Disabled reason of the library Play and Shuffle buttons when nothing matches.
  ///
  /// In en, this message translates to:
  /// **'Nothing to play'**
  String get libraryNothingToPlay;

  /// Play tooltip on the Albums tab; the count is the filtered album count (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Play the 1 album shown} other{Play the {count} albums shown}}'**
  String libraryPlayAlbumsShown(int count);

  /// Shuffle tooltip on the Albums tab (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Shuffle the 1 album shown} other{Shuffle the {count} albums shown}}'**
  String libraryShuffleAlbumsShown(int count);

  /// Play tooltip on the Tracks tab (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Play the 1 track shown} other{Play the {count} tracks shown}}'**
  String libraryPlayTracksShown(int count);

  /// Shuffle tooltip on the Tracks tab (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Shuffle the 1 track shown} other{Shuffle the {count} tracks shown}}'**
  String libraryShuffleTracksShown(int count);

  /// Selection bar label (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 selected} other{{count} selected}}'**
  String librarySelectedCount(int count);

  /// Tooltip of the selection bar's close button (UX_SPEC §4.2).
  ///
  /// In en, this message translates to:
  /// **'Clear selection'**
  String get libraryClearSelection;

  /// Section header for one disc of a multi-disc album (UX_SPEC §4.3).
  ///
  /// In en, this message translates to:
  /// **'Disc {number}'**
  String albumDisc(int number);

  /// Artist album count on master rows and the artist header.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 album} other{{count} albums}}'**
  String artistAlbumCount(int count);

  /// Heading of the artist detail's most-played list (UX_SPEC §4.3).
  ///
  /// In en, this message translates to:
  /// **'Most played'**
  String get artistMostPlayed;

  /// Expands the artist detail's most-played list (UX_SPEC §4.3).
  ///
  /// In en, this message translates to:
  /// **'Show all'**
  String get artistShowAll;

  /// Collapses the artist detail's most-played list (UX_SPEC §4.3).
  ///
  /// In en, this message translates to:
  /// **'Show less'**
  String get artistShowLess;

  /// Artist detail error state for a stale key (UX_SPEC §8.1 S4).
  ///
  /// In en, this message translates to:
  /// **'This artist is not in your library any more'**
  String get artistNotFound;

  /// Artist detail empty state (UX_SPEC §8.1 S4).
  ///
  /// In en, this message translates to:
  /// **'No albums'**
  String get artistNoAlbums;

  /// Artist action: re-fetch the artist picture online (GAP-B3).
  ///
  /// In en, this message translates to:
  /// **'Refresh picture'**
  String get actionRefreshPicture;

  /// Album action: scan this album for ReplayGain (GAP-E7).
  ///
  /// In en, this message translates to:
  /// **'Scan ReplayGain'**
  String get actionScanReplayGain;

  /// First-run onboarding title (UX_SPEC §4.10 S16).
  ///
  /// In en, this message translates to:
  /// **'Add your music'**
  String get onboardingTitle;

  /// First-run onboarding body sentence (UX_SPEC §4.10 S16).
  ///
  /// In en, this message translates to:
  /// **'Azurose reads the folders you choose and keeps them up to date.'**
  String get onboardingBody;

  /// First-run primary action: open the folder picker (UX_SPEC §4.10 S16).
  ///
  /// In en, this message translates to:
  /// **'Choose folders'**
  String get onboardingChooseFolders;

  /// First-run secondary action: leave onboarding and show the empty library (UX_SPEC §4.10 S16).
  ///
  /// In en, this message translates to:
  /// **'Skip for now'**
  String get onboardingSkip;

  /// Onboarding body shown when the folder picker itself fails (UX_SPEC §8.1 S16 error column is the Android permission case; the desktop picker failure reuses the same screen).
  ///
  /// In en, this message translates to:
  /// **'Azurose couldn\'t open the folder picker. Try again.'**
  String get onboardingPickFailedBody;

  /// Onboarding body when no system folder picker exists (no FileChooser portal): no useless retry is offered, only Skip (WP5.13 review).
  ///
  /// In en, this message translates to:
  /// **'The system folder picker isn\'t available here. Skip for now — you can add music later.'**
  String get onboardingPickerUnavailableBody;

  /// Empty-library title while the first scan runs (UX_SPEC §4.10: the Albums empty state shows "Scanning" instead of "Add music").
  ///
  /// In en, this message translates to:
  /// **'Scanning'**
  String get libraryEmptyScanning;

  /// Body of the scanning empty state (UX_SPEC §4.10, §8.1 S2 partial).
  ///
  /// In en, this message translates to:
  /// **'Your music appears here as the scan finds it.'**
  String get libraryEmptyScanningBody;

  /// Second sentence of the library read-failure error state (UX_SPEC §8.1 S2, §8.2 rule 2).
  ///
  /// In en, this message translates to:
  /// **'Try again. Restart Azurose if this keeps happening.'**
  String get libraryLoadErrorBody;

  /// Copies the technical detail behind an error state to the clipboard (UX_SPEC §8.2 rule 2).
  ///
  /// In en, this message translates to:
  /// **'Copy details'**
  String get commonCopyDetails;

  /// Dismisses a one-time dialog without taking its main action (UX_SPEC §8.4).
  ///
  /// In en, this message translates to:
  /// **'Dismiss'**
  String get commonDismiss;

  /// Title of the restored-from-backup dialog (UX_SPEC §8.4).
  ///
  /// In en, this message translates to:
  /// **'Library restored from a backup'**
  String get restoredTitle;

  /// Body of the restored-from-backup dialog (UX_SPEC §8.4).
  ///
  /// In en, this message translates to:
  /// **'Your library file was damaged, so Azurose restored the last good copy. Rescan to pick up recent changes.'**
  String get restoredBody;

  /// Dialog action that rescans after a restore (UX_SPEC §8.4).
  ///
  /// In en, this message translates to:
  /// **'Rescan'**
  String get restoredRescan;

  /// Snackbar when the Library empty state's folder picker fails (WP5.13 review; Library has no Skip, so this is Library-specific copy).
  ///
  /// In en, this message translates to:
  /// **'Azurose couldn\'t open the folder picker. Try again.'**
  String get libraryAddMusicFailed;

  /// Snackbar when no system folder picker exists and Library's Add music is used (WP5.13 review; no Skip sentence, Library has no Skip).
  ///
  /// In en, this message translates to:
  /// **'The system folder picker isn\'t available here.'**
  String get libraryAddMusicUnavailable;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
