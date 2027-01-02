import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_vi.dart';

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
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('vi'),
  ];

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

  /// Destination 4 slot while YouTube Music is enabled (D-30, UX_SPEC §2.6).
  ///
  /// In en, this message translates to:
  /// **'YT Music'**
  String get navYtMusic;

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

  /// Overflow menu entry that opens the desktop mini-player window (UX_SPEC §2.4, D-30).
  ///
  /// In en, this message translates to:
  /// **'Mini player'**
  String get playerMiniPlayer;

  /// Tooltip of the desktop title bar button that toggles the mini-player window (UX_SPEC §2.4, D-30).
  ///
  /// In en, this message translates to:
  /// **'Mini player (Ctrl+M)'**
  String get playerMiniPlayerTooltip;

  /// Tooltip of the mini-player window's button that returns to the main window (UX_SPEC §2.4 item 6).
  ///
  /// In en, this message translates to:
  /// **'Open Azurose'**
  String get playerMiniOpenMain;

  /// Artist line of the mini-player window when no track is loaded (iced parity).
  ///
  /// In en, this message translates to:
  /// **'Azurose Mini'**
  String get playerMiniEmptyArtist;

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

  /// Placeholder in the full player's Up next list when no upcoming tracks remain.
  ///
  /// In en, this message translates to:
  /// **'End of queue'**
  String get queueEndOfQueue;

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

  /// Android library setting label: runtime media and notification permissions (UX_SPEC §6.2 group 4).
  ///
  /// In en, this message translates to:
  /// **'Music access'**
  String get settingsAndroidMusicAccess;

  /// One-line description of the Android music access action (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Let Azurose read audio, cover art and send media notifications.'**
  String get settingsAndroidMusicAccessDescription;

  /// Android library action: request the media and notification runtime permissions and rescan.
  ///
  /// In en, this message translates to:
  /// **'Allow access'**
  String get settingsAndroidMusicAccessAction;

  /// Snackbar after Android media access was denied in Settings → Library.
  ///
  /// In en, this message translates to:
  /// **'Music access was not granted.'**
  String get settingsAndroidMusicAccessDenied;

  /// Snackbar when the Android library feed refresh failed in Settings → Library.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t refresh the music library. Try again.'**
  String get settingsAndroidMusicRefreshFailed;

  /// One-line description of the library folders list (UX_SPEC §10.5).
  ///
  /// In en, this message translates to:
  /// **'Folders Azurose scans for music.'**
  String get settingsLibraryFoldersDescription;

  /// iOS library guidance: the app Documents folder is exposed in the Files app and folders can be chosen with the document picker (WP9.6/WP9.7).
  ///
  /// In en, this message translates to:
  /// **'Add music through the Files app (On My iPhone → Azurose), or choose a folder below.'**
  String get settingsIosDocumentsHint;

  /// iOS Settings → Library: the name of the app's own Documents folder in the list of library folders (WP9.6).
  ///
  /// In en, this message translates to:
  /// **'Azurose folder in the Files app'**
  String get settingsIosDocumentsFolder;

  /// iOS Settings → Library action: open the document picker for music folders (WP9.7).
  ///
  /// In en, this message translates to:
  /// **'Choose folder…'**
  String get settingsIosChooseFolder;

  /// iOS Settings → Library action: copy the sanitized iOS picker/import diagnostics log to the clipboard.
  ///
  /// In en, this message translates to:
  /// **'Copy import log'**
  String get settingsIosCopyLog;

  /// Snackbar after copying the iOS import diagnostics log.
  ///
  /// In en, this message translates to:
  /// **'Import log copied.'**
  String get settingsIosLogCopied;

  /// Snackbar when the iOS import diagnostics log is empty or unavailable.
  ///
  /// In en, this message translates to:
  /// **'No import log yet.'**
  String get settingsIosLogEmpty;

  /// Warning shown under an iOS library folder whose saved security-scoped bookmark failed to open.
  ///
  /// In en, this message translates to:
  /// **'Access expired — choose this folder again to reconnect.'**
  String get settingsIosFolderAccessLost;

  /// Button to re-pick an iOS library folder whose bookmark lost access.
  ///
  /// In en, this message translates to:
  /// **'Reconnect'**
  String get settingsIosReconnectFolder;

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

  /// Appearance setting label: pick Material 3 seed from default, cover, or wallpaper.
  ///
  /// In en, this message translates to:
  /// **'Material color source'**
  String get settingsAccentSource;

  /// One-line description of the Material color source setting.
  ///
  /// In en, this message translates to:
  /// **'Tint the app from the default palette, the playing cover, or your device wallpaper.'**
  String get settingsAccentSourceDescription;

  /// Material color source option: fixed default Azurose palette.
  ///
  /// In en, this message translates to:
  /// **'Default'**
  String get settingsAccentSourceDefault;

  /// Material color source option: extract accent from the playing cover.
  ///
  /// In en, this message translates to:
  /// **'Cover'**
  String get settingsAccentSourceCover;

  /// Material color source option: extract accent from the device wallpaper.
  ///
  /// In en, this message translates to:
  /// **'Wallpaper'**
  String get settingsAccentSourceWallpaper;

  /// Appearance setting label: uniform interface scaling.
  ///
  /// In en, this message translates to:
  /// **'Interface scale'**
  String get settingsAppScale;

  /// One-line description of the interface scale setting.
  ///
  /// In en, this message translates to:
  /// **'Scale the interface to fit your screen without breaking the layout.'**
  String get settingsAppScaleDescription;

  /// Button to reset interface scale back to 100%.
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get settingsAppScaleReset;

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

  /// The UI language setting (WP5.17, D-24(10)): a row in the Appearance group (no General group exists in UX_SPEC §6.1).
  ///
  /// In en, this message translates to:
  /// **'Language'**
  String get settingsLanguage;

  /// One-line description of the language setting.
  ///
  /// In en, this message translates to:
  /// **'The language of the app. System follows your desktop.'**
  String get settingsLanguageDescription;

  /// Language choice 1: follow the platform locale.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get settingsLanguageSystem;

  /// Language choice 2: English. The endonym is the same in every locale.
  ///
  /// In en, this message translates to:
  /// **'English'**
  String get settingsLanguageEnglish;

  /// Language choice 3: Vietnamese, shown as its endonym in every locale.
  ///
  /// In en, this message translates to:
  /// **'Tiếng Việt'**
  String get settingsLanguageVietnamese;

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

  /// Compact Library strip label when a filter text or chip is active (WP6.11).
  ///
  /// In en, this message translates to:
  /// **'Filtered'**
  String get libraryFiltered;

  /// Tooltip of the compact Library header's sort menu button (Compose 1.0.1, WP6.11).
  ///
  /// In en, this message translates to:
  /// **'Sort albums'**
  String get librarySortAlbums;

  /// Tooltip of the compact Library toolbar's expand/collapse button (WP6.10).
  ///
  /// In en, this message translates to:
  /// **'Filters and sorting'**
  String get libraryFiltersSortTooltip;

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

  /// Short label for ascending date/year sort order.
  ///
  /// In en, this message translates to:
  /// **'Oldest'**
  String get librarySortOrderOldest;

  /// Short label for descending date/year sort order.
  ///
  /// In en, this message translates to:
  /// **'Newest'**
  String get librarySortOrderNewest;

  /// Short label for ascending play count sort order.
  ///
  /// In en, this message translates to:
  /// **'Fewest'**
  String get librarySortOrderFewest;

  /// Short label for descending play count sort order.
  ///
  /// In en, this message translates to:
  /// **'Most'**
  String get librarySortOrderMost;

  /// Short label for ascending alphabetical sort order.
  ///
  /// In en, this message translates to:
  /// **'A–Z'**
  String get librarySortOrderAZ;

  /// Short label for descending alphabetical sort order.
  ///
  /// In en, this message translates to:
  /// **'Z–A'**
  String get librarySortOrderZA;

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

  /// First-run onboarding title on Android (UX_SPEC §4.10 S16).
  ///
  /// In en, this message translates to:
  /// **'Allow access to your music'**
  String get onboardingAndroidTitle;

  /// First-run onboarding body sentence on Android (UX_SPEC §4.10 S16).
  ///
  /// In en, this message translates to:
  /// **'Azurose reads the music on this device and keeps your library up to date.'**
  String get onboardingAndroidBody;

  /// First-run primary action on Android: request media and notification access (UX_SPEC §4.10 S16).
  ///
  /// In en, this message translates to:
  /// **'Allow access'**
  String get onboardingAndroidAllow;

  /// First-run onboarding body on Android after the media permission was denied (UX_SPEC §8.1 S16 error column).
  ///
  /// In en, this message translates to:
  /// **'Azurose can\'t read your music without permission. Try again or allow it in Android settings.'**
  String get onboardingAndroidDeniedBody;

  /// First-run onboarding body on Android when the library feed refresh failed (UX_SPEC §8.1 S16 error column).
  ///
  /// In en, this message translates to:
  /// **'Azurose couldn\'t refresh your music library. Try again.'**
  String get onboardingAndroidRefreshFailedBody;

  /// First-run onboarding title on iOS (WP9.7).
  ///
  /// In en, this message translates to:
  /// **'Add your music'**
  String get onboardingIosTitle;

  /// First-run onboarding body on iOS explaining the Files app Documents folder, the folder picker and the supported AVFoundation formats (WP9.6/WP9.7).
  ///
  /// In en, this message translates to:
  /// **'Choose a folder, add single files, or put them in the Azurose folder in the Files app. Supported formats: FLAC, ALAC, AAC, MP3, WAV and AIFF.'**
  String get onboardingIosBody;

  /// First-run onboarding primary action on iOS: open the document picker for music folders (WP9.7).
  ///
  /// In en, this message translates to:
  /// **'Choose folder…'**
  String get onboardingIosChooseFolder;

  /// Label and tooltip on iOS track rows whose audio format the AVFoundation backend cannot decode (WP9.4/WP9.7).
  ///
  /// In en, this message translates to:
  /// **'Not supported on iOS'**
  String get iosUnsupportedFormatLabel;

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

  /// Snackbar when the iOS file picker fails or none of the picked files could be copied into the app's Documents folder.
  ///
  /// In en, this message translates to:
  /// **'Azurose couldn\'t add those files. Try again.'**
  String get libraryAddFilesFailed;

  /// Snackbar when no system folder picker exists and Library's Add music is used (WP5.13 review; no Skip sentence, Library has no Skip).
  ///
  /// In en, this message translates to:
  /// **'The system folder picker isn\'t available here.'**
  String get libraryAddMusicUnavailable;

  /// Stats rolling range: this week (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Week'**
  String get statsRangeWeek;

  /// Stats rolling range: the last four weeks (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'4 weeks'**
  String get statsRange4Weeks;

  /// Stats rolling range: the last six months (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'6 months'**
  String get statsRange6Months;

  /// Stats rolling range: all recorded listening (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Lifetime'**
  String get statsRangeLifetime;

  /// Button that opens the month/year picker (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Pick month or year…'**
  String get statsPickMonthOrYear;

  /// Title of the month/year picker dialog (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Pick month or year'**
  String get statsPickTitle;

  /// Month dropdown label in the stats picker.
  ///
  /// In en, this message translates to:
  /// **'Month'**
  String get statsMonthLabel;

  /// Year dropdown label in the stats picker.
  ///
  /// In en, this message translates to:
  /// **'Year'**
  String get statsYearLabel;

  /// Stats chip stepper: previous month (UX_SPEC §4.9 wireframe).
  ///
  /// In en, this message translates to:
  /// **'Previous month'**
  String get statsPreviousMonth;

  /// Stats chip stepper: next month (UX_SPEC §4.9 wireframe).
  ///
  /// In en, this message translates to:
  /// **'Next month'**
  String get statsNextMonth;

  /// Stats chip stepper: previous year (UX_SPEC §4.9 wireframe).
  ///
  /// In en, this message translates to:
  /// **'Previous year'**
  String get statsPreviousYear;

  /// Stats chip stepper: next year (UX_SPEC §4.9 wireframe).
  ///
  /// In en, this message translates to:
  /// **'Next year'**
  String get statsNextYear;

  /// Confirm action of the month/year picker dialog.
  ///
  /// In en, this message translates to:
  /// **'Show'**
  String get statsShow;

  /// Stats tab: the overview (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Overview'**
  String get statsTabOverview;

  /// Stats tab: top tracks (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Tracks'**
  String get statsTabTracks;

  /// Stats tab: top artists (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Artists'**
  String get statsTabArtists;

  /// Stats tab: top albums (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Albums'**
  String get statsTabAlbums;

  /// Stats tab: recent listens (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'History'**
  String get statsTabHistory;

  /// Button that opens the recap story (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Open recap'**
  String get statsOpenRecap;

  /// Title of the due-recap card on Stats (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'{period} recap'**
  String statsDueRecapTitle(String period);

  /// Stats KPI tile: total listening time in the period.
  ///
  /// In en, this message translates to:
  /// **'Listening time'**
  String get statsKpiListenTime;

  /// Stats KPI tile: play count in the period.
  ///
  /// In en, this message translates to:
  /// **'Plays'**
  String get statsKpiPlays;

  /// Stats KPI tile: distinct tracks in the period.
  ///
  /// In en, this message translates to:
  /// **'Tracks'**
  String get statsKpiTracks;

  /// Stats KPI tile: distinct artists in the period.
  ///
  /// In en, this message translates to:
  /// **'Artists'**
  String get statsKpiArtists;

  /// Stats KPI tile: distinct albums in the period.
  ///
  /// In en, this message translates to:
  /// **'Albums'**
  String get statsKpiAlbums;

  /// Stats KPI tile: days with listening in the period.
  ///
  /// In en, this message translates to:
  /// **'Active days'**
  String get statsKpiActiveDays;

  /// Stats KPI sub-line: longest run of active days.
  ///
  /// In en, this message translates to:
  /// **'{count}-day best streak'**
  String statsKpiBestStreak(int count);

  /// Stats KPI sub-line: change against the previous period, preformatted with its sign.
  ///
  /// In en, this message translates to:
  /// **'{change} vs previous period'**
  String statsDeltaVsPrevious(String change);

  /// Stats chart panel: listening time over the period (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Activity'**
  String get statsActivity;

  /// Stats activity chart caption for day-granularity periods.
  ///
  /// In en, this message translates to:
  /// **'Listening time per day'**
  String get statsActivityPerDay;

  /// Stats activity chart caption for month-granularity periods.
  ///
  /// In en, this message translates to:
  /// **'Listening time per month'**
  String get statsActivityPerMonth;

  /// Stats activity chart caption for lifetime periods.
  ///
  /// In en, this message translates to:
  /// **'Listening time per year'**
  String get statsActivityPerYear;

  /// Stats chart panel: listening time by hour of day (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'When you listen'**
  String get statsWhenYouListen;

  /// Stats chart panel: listening time by weekday (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Weekdays'**
  String get statsWeekdays;

  /// Stats panel: the period's most played artists.
  ///
  /// In en, this message translates to:
  /// **'Top artists'**
  String get statsTopArtists;

  /// Stats panel: the period's most played tracks.
  ///
  /// In en, this message translates to:
  /// **'Top tracks'**
  String get statsTopTracks;

  /// Stats panel: the period's most played albums.
  ///
  /// In en, this message translates to:
  /// **'Top albums'**
  String get statsTopAlbums;

  /// Stats overview: open the full ranked list tab.
  ///
  /// In en, this message translates to:
  /// **'See all'**
  String get statsSeeAll;

  /// Ranked row sub-line: plays and listening time, time preformatted.
  ///
  /// In en, this message translates to:
  /// **'{plays, plural, =1{1 play} other{{plays} plays}} · {time}'**
  String statsPlaysLine(int plays, String time);

  /// Stats panel title for the derived listener persona.
  ///
  /// In en, this message translates to:
  /// **'Listener type'**
  String get statsListenerType;

  /// Stats persona panel line: the period's busiest day, both parts preformatted.
  ///
  /// In en, this message translates to:
  /// **'Busiest day: {date} · {time}'**
  String statsBusiestDay(String date, String time);

  /// Stats persona panel line: artists first heard in the period.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 new artist discovered} other{{count} new artists discovered}}'**
  String statsNewArtists(int count);

  /// Stats panel: where the period's listens came from.
  ///
  /// In en, this message translates to:
  /// **'Sources'**
  String get statsSources;

  /// Stats sources legend line; numbers preformatted by the caller.
  ///
  /// In en, this message translates to:
  /// **'{source} · {count} ({pct}%)'**
  String statsSourceLine(String source, String count, int pct);

  /// Semantics label for the sources segmented bar.
  ///
  /// In en, this message translates to:
  /// **'Where your listens come from'**
  String get statsSourcesLabel;

  /// Listener persona name (engine-derived).
  ///
  /// In en, this message translates to:
  /// **'Night owl'**
  String get statsPersonaNightOwl;

  /// Listener persona blurb.
  ///
  /// In en, this message translates to:
  /// **'Most of your music plays after dark.'**
  String get statsPersonaNightOwlDescription;

  /// Listener persona name (engine-derived).
  ///
  /// In en, this message translates to:
  /// **'Early bird'**
  String get statsPersonaEarlyBird;

  /// Listener persona blurb.
  ///
  /// In en, this message translates to:
  /// **'You start the day with music already playing.'**
  String get statsPersonaEarlyBirdDescription;

  /// Listener persona name (engine-derived).
  ///
  /// In en, this message translates to:
  /// **'The loyalist'**
  String get statsPersonaLoyalist;

  /// Listener persona blurb.
  ///
  /// In en, this message translates to:
  /// **'You know what you love and you keep coming back to it.'**
  String get statsPersonaLoyalistDescription;

  /// Listener persona name (engine-derived).
  ///
  /// In en, this message translates to:
  /// **'The explorer'**
  String get statsPersonaExplorer;

  /// Listener persona blurb.
  ///
  /// In en, this message translates to:
  /// **'Always digging for something you haven\'t heard.'**
  String get statsPersonaExplorerDescription;

  /// Listener persona name (engine-derived).
  ///
  /// In en, this message translates to:
  /// **'The marathoner'**
  String get statsPersonaMarathoner;

  /// Listener persona blurb.
  ///
  /// In en, this message translates to:
  /// **'Long sessions, barely a pause.'**
  String get statsPersonaMarathonerDescription;

  /// Listener persona name (engine-derived).
  ///
  /// In en, this message translates to:
  /// **'The eclectic'**
  String get statsPersonaEclectic;

  /// Listener persona blurb.
  ///
  /// In en, this message translates to:
  /// **'No single sound holds you for long.'**
  String get statsPersonaEclecticDescription;

  /// Listen source label: played in Azurose (engine ListenSource::Local).
  ///
  /// In en, this message translates to:
  /// **'Azurose'**
  String get statsSourceLocal;

  /// Listen source label: imported from Spotify.
  ///
  /// In en, this message translates to:
  /// **'Spotify'**
  String get statsSourceSpotify;

  /// Listen source label: imported from Apple Music.
  ///
  /// In en, this message translates to:
  /// **'Apple Music'**
  String get statsSourceAppleMusic;

  /// Listen source label: imported from Last.fm.
  ///
  /// In en, this message translates to:
  /// **'Last.fm'**
  String get statsSourceLastFm;

  /// Listen source label: imported from ListenBrainz.
  ///
  /// In en, this message translates to:
  /// **'ListenBrainz'**
  String get statsSourceListenBrainz;

  /// Listen source label: imported from YouTube Music.
  ///
  /// In en, this message translates to:
  /// **'YouTube Music'**
  String get statsSourceYouTubeMusic;

  /// Stats loading line for a big history (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'Calculating…'**
  String get statsCalculating;

  /// Stats empty state title: the history holds no listens (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'No listens yet'**
  String get statsNoListensTitle;

  /// Stats empty state body: when a listen counts and how to fill the page (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'A listen counts when you play at least half of a track or four minutes of it. Plays in Azurose are recorded here automatically, or import your history from another service.'**
  String get statsNoListensBody;

  /// Stats period-empty panel title: no listens in the chosen period.
  ///
  /// In en, this message translates to:
  /// **'Nothing here'**
  String get statsNoListensPeriodTitle;

  /// Stats period-empty panel body.
  ///
  /// In en, this message translates to:
  /// **'No listens in this period. Pick another period above.'**
  String get statsNoListensPeriodBody;

  /// Stats history-off state title (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'Listening history is off'**
  String get statsHistoryOffTitle;

  /// Stats history-off state body (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'Turn it on to see your stats. New plays are not recorded while it is off; existing history stays.'**
  String get statsHistoryOffBody;

  /// Stats history-off action: writes the ListeningStats setting (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'Turn on listening history'**
  String get statsTurnOnHistory;

  /// Stats error state title (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'Can\'t read your history'**
  String get statsErrorTitle;

  /// Stats error state body (UX_SPEC §8.2 rule 2).
  ///
  /// In en, this message translates to:
  /// **'Your listening history could not be read. Try again.'**
  String get statsErrorBody;

  /// Stats banner while a history import runs (UX_SPEC §8.1).
  ///
  /// In en, this message translates to:
  /// **'Importing {file}…'**
  String statsImporting(String file);

  /// Stats History tab panel title.
  ///
  /// In en, this message translates to:
  /// **'Recent listens'**
  String get statsRecentListens;

  /// Stats History tab: the period holds no listens to list.
  ///
  /// In en, this message translates to:
  /// **'No listens yet.'**
  String get statsNoRecentListens;

  /// Stats History tab section: per-source imported listens with a remove action (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Imported listens'**
  String get statsImportedListens;

  /// Stats History tab: remove one source's imported listens.
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get statsClearSourceAction;

  /// Confirmation title for clearing one source's imported listens.
  ///
  /// In en, this message translates to:
  /// **'Remove imported listens?'**
  String get statsClearSourceTitle;

  /// Confirmation body for a per-source clear: count and source preformatted.
  ///
  /// In en, this message translates to:
  /// **'This deletes {count, plural, =1{your 1 listen} other{all {count} listens}} imported from {source}. Export first if you want a copy.'**
  String statsClearSourceBody(int count, String source);

  /// Confirmation body for a per-source clear when the all-time count is not loaded yet.
  ///
  /// In en, this message translates to:
  /// **'This deletes all listens imported from {source} across your whole history. Export first if you want a copy.'**
  String statsClearSourceBodyAll(String source);

  /// Stats panel heading above the latest import report.
  ///
  /// In en, this message translates to:
  /// **'Last import'**
  String get statsLastImport;

  /// Import report line: a file whose format the engine did not detect.
  ///
  /// In en, this message translates to:
  /// **'unknown format'**
  String get statsImportFileUnknownFormat;

  /// Import report per-file line; numbers preformatted by the caller.
  ///
  /// In en, this message translates to:
  /// **'{name} · {format} · {listens, plural, =1{1 listen} other{{listens} listens}} · {skipped} skipped'**
  String statsImportFileLine(
    String name,
    String format,
    int listens,
    int skipped,
  );

  /// Import report totals line; numbers preformatted by the caller.
  ///
  /// In en, this message translates to:
  /// **'{added, plural, =1{1 added} other{{added} added}} · {duplicates, plural, =1{1 duplicate} other{{duplicates} duplicates}} · {matched} linked to library tracks'**
  String statsImportSummary(int added, int duplicates, int matched);

  /// Recent-listen relative time: under a minute ago.
  ///
  /// In en, this message translates to:
  /// **'just now'**
  String get statsJustNow;

  /// Recent-listen relative time.
  ///
  /// In en, this message translates to:
  /// **'{minutes} min ago'**
  String statsMinutesAgo(int minutes);

  /// Recent-listen relative time.
  ///
  /// In en, this message translates to:
  /// **'{hours} h ago'**
  String statsHoursAgo(int hours);

  /// Recent-listen relative time.
  ///
  /// In en, this message translates to:
  /// **'{days} d ago'**
  String statsDaysAgo(int days);

  /// Short weekday label (chart tick), Monday first.
  ///
  /// In en, this message translates to:
  /// **'Mon'**
  String get statsWeekdayMon;

  /// Short weekday label (chart tick).
  ///
  /// In en, this message translates to:
  /// **'Tue'**
  String get statsWeekdayTue;

  /// Short weekday label (chart tick).
  ///
  /// In en, this message translates to:
  /// **'Wed'**
  String get statsWeekdayWed;

  /// Short weekday label (chart tick).
  ///
  /// In en, this message translates to:
  /// **'Thu'**
  String get statsWeekdayThu;

  /// Short weekday label (chart tick).
  ///
  /// In en, this message translates to:
  /// **'Fri'**
  String get statsWeekdayFri;

  /// Short weekday label (chart tick).
  ///
  /// In en, this message translates to:
  /// **'Sat'**
  String get statsWeekdaySat;

  /// Short weekday label (chart tick).
  ///
  /// In en, this message translates to:
  /// **'Sun'**
  String get statsWeekdaySun;

  /// Semantics label for the activity bar chart; unit and peak preformatted.
  ///
  /// In en, this message translates to:
  /// **'Activity chart: listening time per {unit}. Busiest: {peak}.'**
  String statsActivityChartLabel(String unit, String peak);

  /// Semantics label for the hour-of-day chart; both parts preformatted.
  ///
  /// In en, this message translates to:
  /// **'Listening clock chart: busiest hour {hour}, {time}.'**
  String statsClockChartLabel(String hour, String time);

  /// Semantics label for the weekday chart; both parts preformatted.
  ///
  /// In en, this message translates to:
  /// **'Weekdays chart: busiest day {day}, {time}.'**
  String statsWeekdaysChartLabel(String day, String time);

  /// Recap loading state (UX_SPEC §8.1 S15).
  ///
  /// In en, this message translates to:
  /// **'Preparing your recap'**
  String get statsRecapPreparing;

  /// Recap empty state title (UX_SPEC §8.1 S15).
  ///
  /// In en, this message translates to:
  /// **'Not enough listening yet'**
  String get statsRecapEmptyTitle;

  /// Recap empty state body.
  ///
  /// In en, this message translates to:
  /// **'Play some music and your recap fills in.'**
  String get statsRecapEmptyBody;

  /// Recap error state title (UX_SPEC §8.1 S15).
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t build the recap'**
  String get statsRecapErrorTitle;

  /// Recap error state body.
  ///
  /// In en, this message translates to:
  /// **'Your recap could not be prepared. Try again.'**
  String get statsRecapErrorBody;

  /// Semantics label for the story progress strip.
  ///
  /// In en, this message translates to:
  /// **'Recap slide {current} of {total}'**
  String statsRecapProgressLabel(int current, int total);

  /// Recap story: go to the previous slide (also the left tap zone's label).
  ///
  /// In en, this message translates to:
  /// **'Previous slide'**
  String get statsRecapPreviousSlide;

  /// Recap story: go to the next slide (also the right tap zone's label).
  ///
  /// In en, this message translates to:
  /// **'Next slide'**
  String get statsRecapNextSlide;

  /// Recap story close button tooltip; Esc closes too (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Close recap'**
  String get statsRecapCloseTooltip;

  /// Recap story intro title; period preformatted.
  ///
  /// In en, this message translates to:
  /// **'Your {period} recap'**
  String statsRecapYourRecap(String period);

  /// Recap story intro line; numbers and period preformatted.
  ///
  /// In en, this message translates to:
  /// **'{plays, plural, =1{1 play} other{{plays} plays}} across {artists, plural, =1{1 artist} other{{artists} artists}}. Here is how your {period} sounded.'**
  String statsRecapIntroBody(int plays, int artists, String period);

  /// Recap story hint under the intro slide (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Tap right to continue, left to go back. Esc closes.'**
  String get statsRecapTapHint;

  /// Recap minutes slide kicker.
  ///
  /// In en, this message translates to:
  /// **'Minutes listened'**
  String get statsRecapMinutesLabel;

  /// Recap minutes slide sub-line; days preformatted with one decimal.
  ///
  /// In en, this message translates to:
  /// **'that\'s {days} days of music'**
  String statsRecapDaysOfMusic(String days);

  /// Recap minutes slide sub-line; hours preformatted with one decimal.
  ///
  /// In en, this message translates to:
  /// **'that\'s {hours} hours of music'**
  String statsRecapHoursOfMusic(String hours);

  /// Recap minutes slide line; count preformatted.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 different track} other{{count} different tracks}}'**
  String statsRecapDifferentTracks(int count);

  /// Recap first-listen slide kicker.
  ///
  /// In en, this message translates to:
  /// **'First listen'**
  String get statsRecapFirstListenKicker;

  /// Recap top-artist slide kicker.
  ///
  /// In en, this message translates to:
  /// **'Your most played artist'**
  String get statsRecapTopArtistKicker;

  /// Recap top-track slide kicker.
  ///
  /// In en, this message translates to:
  /// **'Your most played track'**
  String get statsRecapTopTrackKicker;

  /// Recap top-albums slide kicker.
  ///
  /// In en, this message translates to:
  /// **'Top albums'**
  String get statsRecapTopAlbumsKicker;

  /// Recap monthly-top slide kicker.
  ///
  /// In en, this message translates to:
  /// **'Month by month'**
  String get statsRecapMonthByMonthKicker;

  /// Recap monthly-top slide headline; month name preformatted.
  ///
  /// In en, this message translates to:
  /// **'{name} was your biggest month'**
  String statsRecapBiggestMonth(String name);

  /// Recap clock slide kicker.
  ///
  /// In en, this message translates to:
  /// **'Listening clock'**
  String get statsRecapClockKicker;

  /// Recap clock slide line; hour preformatted two-digit.
  ///
  /// In en, this message translates to:
  /// **'You listen most around {hour}:00'**
  String statsRecapClockBody(String hour);

  /// Recap habits slide kicker.
  ///
  /// In en, this message translates to:
  /// **'How you listened'**
  String get statsRecapHabitsKicker;

  /// Recap habit tile label; time preformatted.
  ///
  /// In en, this message translates to:
  /// **'busiest day · {time}'**
  String statsHabitBusiestDay(String time);

  /// Recap habit tile label.
  ///
  /// In en, this message translates to:
  /// **'longest streak in a row'**
  String get statsHabitLongestStreak;

  /// Recap habit tile label.
  ///
  /// In en, this message translates to:
  /// **'days with music'**
  String get statsHabitDaysWithMusic;

  /// Recap habit tile label.
  ///
  /// In en, this message translates to:
  /// **'new artists discovered'**
  String get statsHabitNewArtists;

  /// Recap summary slide kicker; period preformatted.
  ///
  /// In en, this message translates to:
  /// **'{period} in review'**
  String statsRecapInReview(String period);

  /// Recap summary slide action: close the story and show Stats.
  ///
  /// In en, this message translates to:
  /// **'Open stats'**
  String get statsRecapOpenStats;

  /// Recap summary slide action: close the story.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get statsRecapDone;

  /// Tooltip of the due-recap card's dismiss button; also marks it seen (UX_SPEC §4.9).
  ///
  /// In en, this message translates to:
  /// **'Dismiss recap'**
  String get statsDismissRecapCard;

  /// Snackbar when writing the ListeningStats setting from Stats fails.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t turn on listening history. Try again.'**
  String get statsTurnOnFailed;

  /// Generic snackbar for a failed history tool action on Stats.
  ///
  /// In en, this message translates to:
  /// **'That didn\'t work. Try again.'**
  String get statsActionFailed;

  /// Unit word in the activity chart semantics label for day-granularity periods.
  ///
  /// In en, this message translates to:
  /// **'day'**
  String get statsUnitDay;

  /// Unit word in the activity chart semantics label for month-granularity periods.
  ///
  /// In en, this message translates to:
  /// **'month'**
  String get statsUnitMonth;

  /// Unit word in the activity chart semantics label for lifetime periods.
  ///
  /// In en, this message translates to:
  /// **'year'**
  String get statsUnitYear;

  /// Period label for the this-week recap range.
  ///
  /// In en, this message translates to:
  /// **'This week'**
  String get statsPeriodThisWeek;

  /// Period label for the last-four-weeks recap range.
  ///
  /// In en, this message translates to:
  /// **'Last 4 weeks'**
  String get statsPeriodLast4Weeks;

  /// Period label for the last-six-months recap range.
  ///
  /// In en, this message translates to:
  /// **'Last 6 months'**
  String get statsPeriodLast6Months;

  /// Listening-duration unit for whole hours; the number is preformatted.
  ///
  /// In en, this message translates to:
  /// **'{hours} h'**
  String statsDurationHours(String hours);

  /// Listening-duration unit for minutes; the number is preformatted.
  ///
  /// In en, this message translates to:
  /// **'{minutes} min'**
  String statsDurationMinutes(String minutes);

  /// Saves the dialog's edits.
  ///
  /// In en, this message translates to:
  /// **'Save'**
  String get commonSave;

  /// Creates the item the dialog describes.
  ///
  /// In en, this message translates to:
  /// **'Create'**
  String get commonCreate;

  /// Leaves the files in the library (O9 Review).
  ///
  /// In en, this message translates to:
  /// **'Keep'**
  String get commonKeep;

  /// Removes the listed items (O9 Review).
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get commonRemove;

  /// Discards unsaved edits (O5).
  ///
  /// In en, this message translates to:
  /// **'Discard'**
  String get commonDiscard;

  /// Closes the dialog without changes.
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get commonClose;

  /// Restores the default (cover, picture).
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get commonReset;

  /// Opens the native image picker.
  ///
  /// In en, this message translates to:
  /// **'Choose image…'**
  String get commonChooseImage;

  /// Runs a provider search.
  ///
  /// In en, this message translates to:
  /// **'Search online'**
  String get commonSearchOnline;

  /// The O3 picker's row state after adding.
  ///
  /// In en, this message translates to:
  /// **'Added'**
  String get commonAdded;

  /// The O3 picker's row state after removing.
  ///
  /// In en, this message translates to:
  /// **'Removed'**
  String get commonRemoved;

  /// An empty search result line.
  ///
  /// In en, this message translates to:
  /// **'No matches'**
  String get commonNoMatches;

  /// Fallback failure line for an overlay action.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong. Try again.'**
  String get commonSaveFailed;

  /// The O9 banner line after a scan found missing files.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 track is missing from your folders} other{{count} tracks are missing from your folders}}'**
  String missingTracksBanner(int count);

  /// Opens the O9 Review dialog.
  ///
  /// In en, this message translates to:
  /// **'Review'**
  String get missingTracksReview;

  /// O9 Review dialog title (UX_SPEC §4.11).
  ///
  /// In en, this message translates to:
  /// **'Remove missing tracks?'**
  String get missingTracksDialogTitle;

  /// O9 Review dialog body (UX_SPEC §4.11).
  ///
  /// In en, this message translates to:
  /// **'Azurose can\'t find these files any more. Removing them also removes them from playlists. Your other files are not touched.'**
  String get missingTracksDialogBody;

  /// Label above the roots the engine reported.
  ///
  /// In en, this message translates to:
  /// **'Searched these folders:'**
  String get missingTracksRoots;

  /// Confirmation after Keep.
  ///
  /// In en, this message translates to:
  /// **'Missing tracks kept'**
  String get missingTracksKept;

  /// O5 album cover picker title.
  ///
  /// In en, this message translates to:
  /// **'Change cover'**
  String get coverPickerTitle;

  /// Cover picker artist field.
  ///
  /// In en, this message translates to:
  /// **'Artist'**
  String get coverPickerArtist;

  /// Cover picker album field.
  ///
  /// In en, this message translates to:
  /// **'Album'**
  String get coverPickerAlbum;

  /// Cover picker search button tooltip.
  ///
  /// In en, this message translates to:
  /// **'Search the enabled services for this album\'s cover'**
  String get coverPickerSearch;

  /// Cover picker while a search runs.
  ///
  /// In en, this message translates to:
  /// **'Searching…'**
  String get coverPickerSearching;

  /// Cover picker result count.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{No covers found} =1{1 cover found} other{{count} covers found}}'**
  String coverPickerFound(int count);

  /// Cover picker: use a local image file.
  ///
  /// In en, this message translates to:
  /// **'Choose image…'**
  String get coverPickerChooseFile;

  /// Cover picker: remove the cached cover.
  ///
  /// In en, this message translates to:
  /// **'Reset cover'**
  String get coverPickerReset;

  /// Cover picker reset description.
  ///
  /// In en, this message translates to:
  /// **'Removes the cached cover so the file\'s own art is used again.'**
  String get coverPickerResetDescription;

  /// Cover picker failure line.
  ///
  /// In en, this message translates to:
  /// **'Could not set the cover.'**
  String get coverPickerApplyFailed;

  /// O5 track lyric picker title.
  ///
  /// In en, this message translates to:
  /// **'Choose lyrics'**
  String get lyricPickerTitle;

  /// Lyric picker empty state.
  ///
  /// In en, this message translates to:
  /// **'No lyrics found for this track.'**
  String get lyricPickerNoResults;

  /// Candidate carries timestamps.
  ///
  /// In en, this message translates to:
  /// **'Synced'**
  String get lyricPickerSynced;

  /// Candidate has no timestamps.
  ///
  /// In en, this message translates to:
  /// **'Plain text'**
  String get lyricPickerPlain;

  /// Candidate is marked instrumental.
  ///
  /// In en, this message translates to:
  /// **'Instrumental'**
  String get lyricPickerInstrumental;

  /// Applies the chosen candidate.
  ///
  /// In en, this message translates to:
  /// **'Use these lyrics'**
  String get lyricPickerApply;

  /// Confirmation after applying lyrics.
  ///
  /// In en, this message translates to:
  /// **'Lyrics saved'**
  String get lyricPickerApplied;

  /// Lyric picker failure line.
  ///
  /// In en, this message translates to:
  /// **'Could not save the lyrics.'**
  String get lyricPickerFailed;

  /// Opens the O5 lyric picker.
  ///
  /// In en, this message translates to:
  /// **'Fetch lyrics…'**
  String get lyricPickerFetch;

  /// O6 lyrics batch dialog title.
  ///
  /// In en, this message translates to:
  /// **'Fetch lyrics for the library'**
  String get lyricsBatchTitle;

  /// O6 description.
  ///
  /// In en, this message translates to:
  /// **'Azurose searches the enabled providers for every track in these folders.'**
  String get lyricsBatchBody;

  /// O6 targets label.
  ///
  /// In en, this message translates to:
  /// **'Folders'**
  String get lyricsBatchFolders;

  /// O6 target picker button.
  ///
  /// In en, this message translates to:
  /// **'Add folder…'**
  String get lyricsBatchAddFolder;

  /// O6 with no provider enabled.
  ///
  /// In en, this message translates to:
  /// **'Enable at least one lyrics provider in Online sources first.'**
  String get lyricsBatchNoProviders;

  /// O6 validation line.
  ///
  /// In en, this message translates to:
  /// **'Add at least one folder.'**
  String get lyricsBatchNoTargets;

  /// O6 save target label.
  ///
  /// In en, this message translates to:
  /// **'Write lyrics to'**
  String get lyricsBatchSaveTarget;

  /// O6 save mode.
  ///
  /// In en, this message translates to:
  /// **'A .lrc file beside each track'**
  String get lyricsBatchSidecar;

  /// O6 save mode.
  ///
  /// In en, this message translates to:
  /// **'The file\'s lyrics tag'**
  String get lyricsBatchEmbed;

  /// O6 save mode.
  ///
  /// In en, this message translates to:
  /// **'Both'**
  String get lyricsBatchBoth;

  /// O6 option.
  ///
  /// In en, this message translates to:
  /// **'Skip tracks that already have lyrics'**
  String get lyricsBatchSkip;

  /// O6 start button.
  ///
  /// In en, this message translates to:
  /// **'Start'**
  String get lyricsBatchStart;

  /// O6 cancel button.
  ///
  /// In en, this message translates to:
  /// **'Cancel batch'**
  String get lyricsBatchCancel;

  /// O6 phase line.
  ///
  /// In en, this message translates to:
  /// **'Discovering audio files…'**
  String get lyricsBatchDiscovering;

  /// O6 progress line.
  ///
  /// In en, this message translates to:
  /// **'{processed} of {total}'**
  String lyricsBatchProgress(int processed, int total);

  /// O6 banner line while running.
  ///
  /// In en, this message translates to:
  /// **'Fetching lyrics · {processed} of {total}'**
  String lyricsBatchRunning(int processed, int total);

  /// O6 summary title.
  ///
  /// In en, this message translates to:
  /// **'Lyrics batch finished'**
  String get lyricsBatchFinishedTitle;

  /// O6 summary title when cancelled.
  ///
  /// In en, this message translates to:
  /// **'Lyrics batch cancelled'**
  String get lyricsBatchCancelledTitle;

  /// O6 summary counts.
  ///
  /// In en, this message translates to:
  /// **'{synced} synced · {plain} plain · {skipped} skipped · {notFound} not found · {failed} failed'**
  String lyricsBatchSummary(
    int synced,
    int plain,
    int skipped,
    int notFound,
    int failed,
  );

  /// O6 hides the dialog into a banner.
  ///
  /// In en, this message translates to:
  /// **'Minimize'**
  String get lyricsBatchMinimize;

  /// O5 tag editor title.
  ///
  /// In en, this message translates to:
  /// **'Edit tags'**
  String get tagEditorTitle;

  /// O5 tag editor title for an album.
  ///
  /// In en, this message translates to:
  /// **'Edit tags · {count} tracks'**
  String tagEditorTitleCount(int count);

  /// O5 helper line.
  ///
  /// In en, this message translates to:
  /// **'Only changed fields are written into the files.'**
  String get tagEditorDescription;

  /// O5 field label.
  ///
  /// In en, this message translates to:
  /// **'Title'**
  String get tagFieldTitle;

  /// O5 field label.
  ///
  /// In en, this message translates to:
  /// **'Artist'**
  String get tagFieldArtist;

  /// O5 field label.
  ///
  /// In en, this message translates to:
  /// **'Album'**
  String get tagFieldAlbum;

  /// O5 field label.
  ///
  /// In en, this message translates to:
  /// **'Album artist'**
  String get tagFieldAlbumArtist;

  /// O5 field label.
  ///
  /// In en, this message translates to:
  /// **'Year'**
  String get tagFieldYear;

  /// O5 field label.
  ///
  /// In en, this message translates to:
  /// **'Track number'**
  String get tagFieldTrack;

  /// O5 field label.
  ///
  /// In en, this message translates to:
  /// **'Disc number'**
  String get tagFieldDisc;

  /// O5 field group label.
  ///
  /// In en, this message translates to:
  /// **'Cover'**
  String get tagFieldCover;

  /// O5 field group label.
  ///
  /// In en, this message translates to:
  /// **'Lyrics'**
  String get tagFieldLyrics;

  /// O5 clears the staged lyrics.
  ///
  /// In en, this message translates to:
  /// **'Clear lyrics'**
  String get tagLyricsClear;

  /// O5 lists per-file failures.
  ///
  /// In en, this message translates to:
  /// **'Some files could not be saved:'**
  String get tagSaveFailed;

  /// O5 confirmation.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Tag saved} other{# tags saved}}'**
  String tagSaved(int count);

  /// O5 discard confirmation title (§8.3).
  ///
  /// In en, this message translates to:
  /// **'Discard your changes?'**
  String get tagDiscardTitle;

  /// O5 discard confirmation body.
  ///
  /// In en, this message translates to:
  /// **'Unsaved edits will be lost.'**
  String get tagDiscardBody;

  /// O5 discard confirmation: stay.
  ///
  /// In en, this message translates to:
  /// **'Keep editing'**
  String get tagDiscardKeep;

  /// O5 numeric field error.
  ///
  /// In en, this message translates to:
  /// **'Enter a whole number.'**
  String get tagInvalidNumber;

  /// O5 with no edits.
  ///
  /// In en, this message translates to:
  /// **'Nothing to save.'**
  String get tagNothingChanged;

  /// S7 title.
  ///
  /// In en, this message translates to:
  /// **'New smart playlist'**
  String get smartEditorNew;

  /// S7 title when editing.
  ///
  /// In en, this message translates to:
  /// **'Edit smart playlist'**
  String get smartEditorEdit;

  /// S7 name field.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get smartName;

  /// S7 validation under the name field.
  ///
  /// In en, this message translates to:
  /// **'Enter a name'**
  String get smartNameRequired;

  /// S7 match-all/any label.
  ///
  /// In en, this message translates to:
  /// **'Match'**
  String get smartMatch;

  /// S7 match all.
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get smartMatchAll;

  /// S7 match any.
  ///
  /// In en, this message translates to:
  /// **'Any'**
  String get smartMatchAny;

  /// S7 after the match choice.
  ///
  /// In en, this message translates to:
  /// **'of these rules'**
  String get smartMatchSuffix;

  /// S7 button.
  ///
  /// In en, this message translates to:
  /// **'Add rule'**
  String get smartAddRule;

  /// S7 per-rule button.
  ///
  /// In en, this message translates to:
  /// **'Remove this rule'**
  String get smartRemoveRule;

  /// S7 sort label.
  ///
  /// In en, this message translates to:
  /// **'Order'**
  String get smartOrder;

  /// S7 limit label.
  ///
  /// In en, this message translates to:
  /// **'Limit'**
  String get smartLimit;

  /// S7 limit placeholder.
  ///
  /// In en, this message translates to:
  /// **'None'**
  String get smartLimitNone;

  /// S7 sort option.
  ///
  /// In en, this message translates to:
  /// **'Album order'**
  String get smartSortAlbum;

  /// S7 sort option.
  ///
  /// In en, this message translates to:
  /// **'Recently added'**
  String get smartSortAddedDesc;

  /// S7 sort option.
  ///
  /// In en, this message translates to:
  /// **'Most played'**
  String get smartSortPlaysDesc;

  /// S7 sort option.
  ///
  /// In en, this message translates to:
  /// **'Recently played'**
  String get smartSortPlayedDesc;

  /// S7 sort option.
  ///
  /// In en, this message translates to:
  /// **'Title (A–Z)'**
  String get smartSortTitle;

  /// S7 sort option.
  ///
  /// In en, this message translates to:
  /// **'Random'**
  String get smartSortRandom;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Title'**
  String get smartFieldTitle;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Artist'**
  String get smartFieldArtist;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Album'**
  String get smartFieldAlbum;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Format'**
  String get smartFieldCodec;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Bit depth'**
  String get smartFieldBits;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Sample rate'**
  String get smartFieldRate;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Year'**
  String get smartFieldYear;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Length'**
  String get smartFieldDuration;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Plays'**
  String get smartFieldPlays;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Last played'**
  String get smartFieldPlayed;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Added'**
  String get smartFieldAdded;

  /// Smart rule field.
  ///
  /// In en, this message translates to:
  /// **'Favorite'**
  String get smartFieldLiked;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'contains'**
  String get smartOpContains;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'does not contain'**
  String get smartOpNotContains;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'is'**
  String get smartOpIs;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'is not'**
  String get smartOpIsNot;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'at least'**
  String get smartOpGte;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'at most'**
  String get smartOpLte;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'equals'**
  String get smartOpEq;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'within'**
  String get smartOpWithin;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'not within'**
  String get smartOpNotWithin;

  /// Smart rule operator.
  ///
  /// In en, this message translates to:
  /// **'never'**
  String get smartOpNever;

  /// Smart rule operator for the favorite field.
  ///
  /// In en, this message translates to:
  /// **'yes'**
  String get smartOpYes;

  /// Smart rule operator for the favorite field.
  ///
  /// In en, this message translates to:
  /// **'no'**
  String get smartOpNo;

  /// Smart rule value field.
  ///
  /// In en, this message translates to:
  /// **'Value'**
  String get smartRuleValue;

  /// S5 master list section heading.
  ///
  /// In en, this message translates to:
  /// **'Smart playlists'**
  String get playlistsSmartSection;

  /// S5 master list section heading.
  ///
  /// In en, this message translates to:
  /// **'Playlists'**
  String get playlistsCustomSection;

  /// S5 empty state title.
  ///
  /// In en, this message translates to:
  /// **'No playlists yet'**
  String get playlistsEmpty;

  /// S5 empty state body.
  ///
  /// In en, this message translates to:
  /// **'Create one with New playlist.'**
  String get playlistsEmptyBody;

  /// O7 create dialog title.
  ///
  /// In en, this message translates to:
  /// **'New playlist'**
  String get playlistCreateTitle;

  /// O7 rename dialog title.
  ///
  /// In en, this message translates to:
  /// **'Rename playlist'**
  String get playlistRenameTitle;

  /// O7 name field.
  ///
  /// In en, this message translates to:
  /// **'Playlist name'**
  String get playlistName;

  /// §8.3 delete-playlist confirmation title.
  ///
  /// In en, this message translates to:
  /// **'Delete “{name}”?'**
  String playlistDeleteTitle(String name);

  /// §8.3 delete-playlist confirmation body.
  ///
  /// In en, this message translates to:
  /// **'The playlist is removed; your music files stay where they are.'**
  String get playlistDeleteBody;

  /// Playlist row subtitle.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{No tracks} =1{1 track} other{{count} tracks}}'**
  String playlistSongs(int count);

  /// O10 dialog title.
  ///
  /// In en, this message translates to:
  /// **'Keyboard shortcuts'**
  String get shortcutsDialogTitle;

  /// O10 search field.
  ///
  /// In en, this message translates to:
  /// **'Search shortcuts'**
  String get shortcutsSearch;

  /// O10 empty search result.
  ///
  /// In en, this message translates to:
  /// **'No matching shortcuts'**
  String get shortcutsNoMatches;

  /// Settings → About action label.
  ///
  /// In en, this message translates to:
  /// **'Open the shortcuts sheet'**
  String get shortcutsOpen;

  /// Settings → About description.
  ///
  /// In en, this message translates to:
  /// **'Every action, in one searchable list.'**
  String get shortcutsSheetDescription;

  /// O4 audio panel title.
  ///
  /// In en, this message translates to:
  /// **'Audio'**
  String get audioPanelTitle;

  /// O4 status line label.
  ///
  /// In en, this message translates to:
  /// **'Bit-perfect status'**
  String get audioPanelBitPerfect;

  /// O4 device refresh button.
  ///
  /// In en, this message translates to:
  /// **'Refresh devices'**
  String get audioPanelRefresh;

  /// O4 link to Settings → Equalizer.
  ///
  /// In en, this message translates to:
  /// **'Open the equalizer'**
  String get audioPanelEqualizer;

  /// Subtitle of the O4 audio panel's equalizer switch showing the active PEQ profile name.
  ///
  /// In en, this message translates to:
  /// **'Profile: {name}'**
  String audioPanelEqualizerProfile(String name);

  /// O4 full settings link.
  ///
  /// In en, this message translates to:
  /// **'Audio settings'**
  String get audioPanelOpenSettings;

  /// O4 when the output is not direct.
  ///
  /// In en, this message translates to:
  /// **'Shared output'**
  String get audioPanelNotDirect;

  /// O4 when the output is direct.
  ///
  /// In en, this message translates to:
  /// **'Direct output'**
  String get audioPanelDirect;

  /// Settings → Online sources action label.
  ///
  /// In en, this message translates to:
  /// **'Fetch lyrics…'**
  String get lyricsBatchOpen;

  /// Settings → Online sources action description.
  ///
  /// In en, this message translates to:
  /// **'Search the enabled providers for every track in your folders.'**
  String get lyricsBatchOpenDescription;

  /// §8.3 remove-from-library title.
  ///
  /// In en, this message translates to:
  /// **'Remove {count, plural, =1{this album} other{# albums}} from your library?'**
  String confirmRemoveAlbumsTitle(int count);

  /// §8.3 remove-from-library body.
  ///
  /// In en, this message translates to:
  /// **'Your music files stay where they are. If the folder is still in your library, a rescan adds them back.'**
  String get confirmRemoveAlbumsBody;

  /// O3 picker title.
  ///
  /// In en, this message translates to:
  /// **'Add to playlist'**
  String get addToPlaylistTitle;

  /// O3 first row.
  ///
  /// In en, this message translates to:
  /// **'New playlist…'**
  String get addToPlaylistNew;

  /// O3 search field.
  ///
  /// In en, this message translates to:
  /// **'Search playlists'**
  String get addToPlaylistSearch;

  /// O3 polite announcement.
  ///
  /// In en, this message translates to:
  /// **'Added “{name}”'**
  String addToPlaylistAdded(String name);

  /// O3 polite announcement.
  ///
  /// In en, this message translates to:
  /// **'Removed from “{name}”'**
  String addToPlaylistRemoved(String name);

  /// Confirms the destructive action.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get commonDelete;

  /// Undo snackbar text after deleting a playlist.
  ///
  /// In en, this message translates to:
  /// **'Deleted “{name}”'**
  String playlistDeleted(String name);

  /// The S5 Favorites row title.
  ///
  /// In en, this message translates to:
  /// **'Favorites'**
  String get playlistsFavorites;

  /// Typed-path fallback title when the image picker is unavailable.
  ///
  /// In en, this message translates to:
  /// **'Enter the image path'**
  String get pickerTypeImagePath;

  /// Field label for the typed image path.
  ///
  /// In en, this message translates to:
  /// **'Image path'**
  String get pickerImagePathLabel;

  /// Typed-path fallback title when the folder picker is unavailable.
  ///
  /// In en, this message translates to:
  /// **'Enter the folder path'**
  String get pickerTypeFolderPath;

  /// Field label for the typed folder path.
  ///
  /// In en, this message translates to:
  /// **'Folder path'**
  String get pickerFolderPathLabel;

  /// Shown before the typed-path fallback.
  ///
  /// In en, this message translates to:
  /// **'The system picker isn\'t available here.'**
  String get pickerUnavailableBody;

  /// Cover picker when the provider search failed.
  ///
  /// In en, this message translates to:
  /// **'Could not search for covers.'**
  String get coverPickerSearchFailed;

  /// Lyric picker when the provider search failed.
  ///
  /// In en, this message translates to:
  /// **'Could not search for lyrics.'**
  String get lyricPickerSearchFailed;

  /// O4 reason: the volume stage alters the signal.
  ///
  /// In en, this message translates to:
  /// **'Volume is applied digitally'**
  String get bitPerfectReasonVolume;

  /// O4 reason: the equalizer alters the signal.
  ///
  /// In en, this message translates to:
  /// **'Equalizer is active'**
  String get bitPerfectReasonEqualizer;

  /// O4 reason: ReplayGain alters the level.
  ///
  /// In en, this message translates to:
  /// **'ReplayGain is applied'**
  String get bitPerfectReasonReplayGain;

  /// O4 reason: resampling alters the stream.
  ///
  /// In en, this message translates to:
  /// **'The sample rate is resampled'**
  String get bitPerfectReasonResampling;

  /// O4 reason: channel mixing alters the stream.
  ///
  /// In en, this message translates to:
  /// **'Channels are mixed'**
  String get bitPerfectReasonChannelMixing;

  /// O4 reason.
  ///
  /// In en, this message translates to:
  /// **'The bit depth is reduced'**
  String get bitPerfectReasonBitDepthReduction;

  /// O4 reason.
  ///
  /// In en, this message translates to:
  /// **'The source is lossy'**
  String get bitPerfectReasonLossyCodec;

  /// O4 reason.
  ///
  /// In en, this message translates to:
  /// **'The output is shared'**
  String get bitPerfectReasonSharedOutput;

  /// O4 reason.
  ///
  /// In en, this message translates to:
  /// **'Direct hardware is unavailable'**
  String get bitPerfectReasonHardwareUnavailable;

  /// O4 reason fallback.
  ///
  /// In en, this message translates to:
  /// **'Another stage alters the signal'**
  String get bitPerfectReasonOther;

  /// S6 row drag handle tooltip.
  ///
  /// In en, this message translates to:
  /// **'Drag to reorder'**
  String get playlistReorderHandle;

  /// S6 header subtitle: track count then total duration.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{No tracks} =1{1 track} other{{count} tracks}} · {duration}'**
  String playlistDetailSubtitle(num count, Object duration);

  /// S6 smart playlist badge.
  ///
  /// In en, this message translates to:
  /// **'Smart playlist'**
  String get playlistSmartBadge;

  /// S6 custom and Favorites playlist type badge.
  ///
  /// In en, this message translates to:
  /// **'Playlist'**
  String get playlistTypeBadge;

  /// S6 error title.
  ///
  /// In en, this message translates to:
  /// **'Can\'t load this playlist'**
  String get playlistDetailLoadError;

  /// S6 error body.
  ///
  /// In en, this message translates to:
  /// **'Check that the music folders are readable, then try again.'**
  String get playlistDetailLoadErrorBody;

  /// S6 not-found title.
  ///
  /// In en, this message translates to:
  /// **'This playlist is not here any more'**
  String get playlistDetailNotFound;

  /// S6 not-found body.
  ///
  /// In en, this message translates to:
  /// **'It was deleted or the collections file changed.'**
  String get playlistDetailNotFoundBody;

  /// S6 empty title.
  ///
  /// In en, this message translates to:
  /// **'This playlist is empty'**
  String get playlistDetailEmpty;

  /// S6 empty body for custom and Favorites.
  ///
  /// In en, this message translates to:
  /// **'Add songs from your library to fill it.'**
  String get playlistDetailEmptyBody;

  /// S6 empty body for a smart playlist.
  ///
  /// In en, this message translates to:
  /// **'No tracks match these rules yet.'**
  String get playlistDetailEmptySmartBody;

  /// S6 empty state action; opens Library.
  ///
  /// In en, this message translates to:
  /// **'Add songs'**
  String get playlistDetailAddSongs;

  /// GAP-B4 dialog title.
  ///
  /// In en, this message translates to:
  /// **'Import from a link'**
  String get playlistLinkImportTitle;

  /// GAP-B4 dialog body.
  ///
  /// In en, this message translates to:
  /// **'Paste a public Spotify or YouTube Music playlist link. Tracks already in your library are matched; the rest are skipped.'**
  String get playlistLinkImportBody;

  /// GAP-B4 URL field.
  ///
  /// In en, this message translates to:
  /// **'Playlist link'**
  String get playlistLinkUrlLabel;

  /// GAP-B4 optional name field helper.
  ///
  /// In en, this message translates to:
  /// **'Leave empty to use the playlist\'s own name.'**
  String get playlistLinkNameHelper;

  /// GAP-B4 validation error.
  ///
  /// In en, this message translates to:
  /// **'Enter a playlist link'**
  String get playlistLinkUrlRequired;

  /// GAP-B4 error when nothing matched.
  ///
  /// In en, this message translates to:
  /// **'No tracks from this link are in your library'**
  String get playlistLinkImportEmpty;

  /// GAP-B4 fallback name when the link has none.
  ///
  /// In en, this message translates to:
  /// **'Imported playlist'**
  String get playlistLinkDefaultName;

  /// GAP-B4 failure message.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t import from this link'**
  String get playlistLinkImportFailed;

  /// GAP-B4 progress label.
  ///
  /// In en, this message translates to:
  /// **'Matching tracks…'**
  String get playlistLinkImporting;

  /// GAP-B4 confirm button.
  ///
  /// In en, this message translates to:
  /// **'Import'**
  String get playlistLinkImportAction;

  /// GAP-B5 backup ZIP dialog title.
  ///
  /// In en, this message translates to:
  /// **'Import this backup?'**
  String get playlistBackupImportTitle;

  /// GAP-B5 backup ZIP summary.
  ///
  /// In en, this message translates to:
  /// **'The backup holds {playlists, plural, =1{1 playlist} other{{playlists} playlists}} and {liked, plural, =1{1 favorite} other{{liked} favorites}}.'**
  String playlistBackupImportBody(num liked, num playlists);

  /// GAP-B5 merge action.
  ///
  /// In en, this message translates to:
  /// **'Merge'**
  String get playlistBackupMerge;

  /// GAP-B5 replace action and confirm button.
  ///
  /// In en, this message translates to:
  /// **'Replace'**
  String get playlistBackupReplace;

  /// §8.3 replace-on-import confirmation title.
  ///
  /// In en, this message translates to:
  /// **'Replace your favorites and playlists with the backup?'**
  String get playlistBackupReplaceTitle;

  /// §8.3 replace-on-import confirmation body.
  ///
  /// In en, this message translates to:
  /// **'This replaces every collection with the backup\'s. Your music files stay where they are.'**
  String get playlistBackupReplaceBody;

  /// S5 header menu entry for an M3U/M3U8 or ZIP file.
  ///
  /// In en, this message translates to:
  /// **'Import playlist or backup…'**
  String get playlistImportFile;

  /// S5 header menu entry for GAP-B4.
  ///
  /// In en, this message translates to:
  /// **'Import from Spotify or YouTube Music link…'**
  String get playlistImportLink;

  /// S5 header menu entry; opens Settings → Backup and restore.
  ///
  /// In en, this message translates to:
  /// **'Backup and restore…'**
  String get playlistsBackupRestore;

  /// S5 import when the native picker is unavailable.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t open the file picker'**
  String get playlistImportPickerFailed;

  /// S5 confirmation while the engine imports a file.
  ///
  /// In en, this message translates to:
  /// **'Importing…'**
  String get playlistImportStarted;

  /// S5 import with an unsupported file type.
  ///
  /// In en, this message translates to:
  /// **'Choose an M3U8 playlist or a ZIP backup'**
  String get playlistImportUnsupportedFile;

  /// S5 import when the archive is unreadable.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t read that file'**
  String get playlistImportFailed;

  /// S5 collections read failure title.
  ///
  /// In en, this message translates to:
  /// **'Can\'t load your playlists'**
  String get playlistsLoadError;

  /// S5 collections read failure body.
  ///
  /// In en, this message translates to:
  /// **'The collections file could not be read.'**
  String get playlistsLoadErrorBody;

  /// Expanded S5 detail pane with no selection.
  ///
  /// In en, this message translates to:
  /// **'Select a playlist'**
  String get playlistsSelectPrompt;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'YouTube Music'**
  String get settingsYtmGroupTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Browse, search and stream YouTube Music. Streams play in the queue and never join your library; plays stay in listening history.'**
  String get settingsYtmGroupDescription;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Enable YouTube Music'**
  String get settingsYtmEnable;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Show the YT Music destination and allow streaming YouTube Music. Replaces Stats in the mobile bar; Stats stays in the Library header.'**
  String get settingsYtmEnableDescription;

  /// Warning dialog title shown before enabling YouTube Music on iOS.
  ///
  /// In en, this message translates to:
  /// **'Enable YouTube Music?'**
  String get settingsYtmIosWarningTitle;

  /// Warning dialog body shifting responsibility to the user when enabling YouTube Music on iOS.
  ///
  /// In en, this message translates to:
  /// **'YouTube Music in Azurose is an unofficial integration and is off by default. Using it may conflict with YouTube\'s Terms of Service or stop working at any time. By enabling it, you accept full responsibility for your account and usage.'**
  String get settingsYtmIosWarningBody;

  /// Confirm button on the YouTube Music disclaimer dialog.
  ///
  /// In en, this message translates to:
  /// **'I understand, enable'**
  String get settingsYtmIosWarningConfirm;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Account'**
  String get settingsYtmAccount;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Manage your YouTube Music sign-in.'**
  String get settingsYtmAccountDescription;

  /// YouTube Music account status with the account name.
  ///
  /// In en, this message translates to:
  /// **'Signed in as {account}'**
  String settingsYtmAccountSignedIn(String account);

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Signed in'**
  String get settingsYtmAccountSignedInGeneric;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Session expired'**
  String get settingsYtmAccountExpired;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Signed out'**
  String get settingsYtmAccountSignedOut;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in'**
  String get settingsYtmSignIn;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in again'**
  String get settingsYtmSignInAgain;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign out'**
  String get settingsYtmSignOut;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Signing in…'**
  String get settingsYtmSigningIn;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Dismiss'**
  String get settingsYtmDismissNotice;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Audio quality'**
  String get settingsYtmQuality;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Stream quality for YouTube Music playback.'**
  String get settingsYtmQualityDescription;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Low'**
  String get settingsYtmQualityLow;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Normal'**
  String get settingsYtmQualityNormal;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'High'**
  String get settingsYtmQualityHigh;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Auto-play radio at end of queue'**
  String get settingsYtmAutoplayRadio;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'When the queue ends on a YouTube Music song, keep playing similar songs.'**
  String get settingsYtmAutoplayRadioDescription;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Music video max height'**
  String get settingsYtmVideoMaxHeight;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Highest video resolution used by the music video view.'**
  String get settingsYtmVideoMaxHeightDescription;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'480p'**
  String get settingsYtmVideoHeight480;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'720p'**
  String get settingsYtmVideoHeight720;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'1080p'**
  String get settingsYtmVideoHeight1080;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Auto-play music video'**
  String get settingsYtmVideoAutoplay;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Start the official music video automatically when a YouTube Music track has one.'**
  String get settingsYtmVideoAutoplayDescription;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Show YouTube Music button on Discord'**
  String get settingsYtmDiscordButton;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Add a YouTube Music listen button to Discord Rich Presence.'**
  String get settingsYtmDiscordButtonDescription;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'YouTube Music'**
  String get ytmTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Search songs, albums, artists'**
  String get ytmSearchHint;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Clear search'**
  String get ytmSearchClear;

  /// YouTube Music header action that reloads the visible feed (Compose 1.0.1, WP6.11).
  ///
  /// In en, this message translates to:
  /// **'Reload'**
  String get ytmReload;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Home'**
  String get ytmSectionHome;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Explore'**
  String get ytmSectionExplore;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Library'**
  String get ytmSectionLibrary;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'YouTube Music account'**
  String get ytmAccount;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in'**
  String get ytmSignIn;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in to YouTube Music'**
  String get ytmSignInTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in to get your mixes, library and liked songs. Without it, browsing and playback still work.'**
  String get ytmSignInBanner;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Your YouTube Music sign-in expired. Sign in again to keep your library and Premium streams.'**
  String get ytmReauthBanner;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Dismiss'**
  String get ytmDismiss;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'YouTube Music is off'**
  String get ytmDisabledTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Turn on YouTube Music in Settings → Online sources to browse and stream it.'**
  String get ytmDisabledBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Open Online sources'**
  String get ytmOpenOnlineSources;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Load more'**
  String get ytmLoadMore;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get ytmRetry;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Nothing to show here yet.'**
  String get ytmEmptyFeed;

  /// Empty YouTube Music search results for the query.
  ///
  /// In en, this message translates to:
  /// **'No results for “{query}”.'**
  String ytmEmptySearch(String query);

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get ytmSearchFilterAll;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Songs'**
  String get ytmSearchFilterSongs;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Albums'**
  String get ytmSearchFilterAlbums;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Artists'**
  String get ytmSearchFilterArtists;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Playlists'**
  String get ytmSearchFilterPlaylists;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Searching YouTube Music…'**
  String get ytmSearching;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in to YouTube Music'**
  String get ytmLibrarySignedOutTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in to see your liked songs, playlists, albums and artists.'**
  String get ytmLibrarySignedOutBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Liked songs'**
  String get ytmLikedSongs;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'No liked songs yet.'**
  String get ytmLikedEmpty;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Saved playlists'**
  String get ytmSavedPlaylists;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'No saved playlists yet.'**
  String get ytmSavedPlaylistsEmpty;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Saved albums'**
  String get ytmSavedAlbums;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'No saved albums yet.'**
  String get ytmSavedAlbumsEmpty;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Saved artists'**
  String get ytmSavedArtists;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'No saved artists yet.'**
  String get ytmSavedArtistsEmpty;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Start radio'**
  String get ytmStartRadio;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Like'**
  String get ytmLike;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Unlike'**
  String get ytmUnlike;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Open in YouTube Music'**
  String get ytmOpenInYoutubeMusic;

  /// YouTube Music track row subtitle: artist and album.
  ///
  /// In en, this message translates to:
  /// **'{artist} · {album}'**
  String ytmTrackSubtitle(String artist, String album);

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Top songs'**
  String get ytmTopSongs;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Albums'**
  String get ytmAlbums;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Singles & EPs'**
  String get ytmSingles;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in to YouTube Music'**
  String get ytmSignInDialogTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Azurose keeps cookies on this device only and never includes them in backups.'**
  String get ytmSignInIntro;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in with YouTube Music'**
  String get ytmSignInWithYoutubeMusic;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Opens YouTube Music in an in-app browser. Sign in with your Google account, then return here.'**
  String get ytmSignInWebViewHint;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Import from browser'**
  String get ytmImportFromBrowser;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Browsers on this computer'**
  String get ytmDetectedBrowsers;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'No browsers detected. Import a cookies.txt file or paste a Cookie header instead.'**
  String get ytmNoBrowsersDetected;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Looking for browsers…'**
  String get ytmDetectingBrowsers;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Import cookies.txt'**
  String get ytmImportCookiesFile;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Paste Cookie header'**
  String get ytmPasteCookieHeader;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Import cookies.txt'**
  String get ytmCookiesFileTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Path to cookies.txt'**
  String get ytmCookiesFileLabel;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Export cookies for music.youtube.com as a Netscape cookies.txt file.'**
  String get ytmCookiesFileHint;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Paste Cookie header'**
  String get ytmPasteCookiesTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Paste a Cookie header copied from music.youtube.com (browser developer tools), or the contents of a cookies.txt export.'**
  String get ytmPasteCookiesBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'SAPISID=…; __Secure-3PAPISID=…'**
  String get ytmPasteCookiesPlaceholder;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Import'**
  String get ytmImport;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get ytmClose;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Or use another sign-in method'**
  String get ytmSignInFallbacks;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'The sign-in stays on this device only. It is never included in backups or exports.'**
  String get ytmSignInPrivacyNote;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t import those cookies'**
  String get ytmCookieImportFailed;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t sign out'**
  String get ytmSignOutFailed;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'YouTube Music isn\'t available'**
  String get ytmErrorDisabledTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'This build doesn\'t include YouTube Music support.'**
  String get ytmErrorDisabledBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in to YouTube Music'**
  String get ytmErrorNotSignedInTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in to use your YouTube Music library, liked songs and playlists.'**
  String get ytmErrorNotSignedInBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Your YouTube Music sign-in expired'**
  String get ytmErrorAuthExpiredTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Sign in again to keep your library and Premium streams.'**
  String get ytmErrorAuthExpiredBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Can\'t reach YouTube Music'**
  String get ytmErrorOfflineTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Check your internet connection and try again.'**
  String get ytmErrorOfflineBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Not available on this device'**
  String get ytmErrorUnsupportedTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'This action isn\'t supported in YouTube Music here.'**
  String get ytmErrorUnsupportedBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t load YouTube Music'**
  String get ytmErrorGenericTitle;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Something went wrong. Try again.'**
  String get ytmErrorGenericBody;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'That didn\'t work. Try again.'**
  String get ytmActionFailed;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Cover'**
  String get playerVideoModeCover;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Video'**
  String get playerVideoModeVideo;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'Loading video…'**
  String get playerVideoLoading;

  /// YouTube Music UI (WP10.2c).
  ///
  /// In en, this message translates to:
  /// **'No music video for this track'**
  String get playerVideoUnavailable;

  /// Full-player video mode header button tooltip when the side panel is visible.
  ///
  /// In en, this message translates to:
  /// **'Hide lyrics & queue (T)'**
  String get playerVideoHidePanel;

  /// Full-player video mode header button tooltip when the side panel is hidden.
  ///
  /// In en, this message translates to:
  /// **'Show lyrics & queue (T)'**
  String get playerVideoShowPanel;

  /// One-time hint shown when entering desktop music-video mode.
  ///
  /// In en, this message translates to:
  /// **'Tip: double-click the video or press T to hide lyrics & queue'**
  String get playerVideoPanelHint;

  /// Tooltip of the sign-in dialog's close icon.
  ///
  /// In en, this message translates to:
  /// **'Close sign-in dialog'**
  String get ytmCloseDialog;

  /// Desktop Library sort button label showing the active sort field.
  ///
  /// In en, this message translates to:
  /// **'Sort: {field}'**
  String librarySortBy(String field);

  /// Desktop Playlists header summary of custom and smart playlist counts.
  ///
  /// In en, this message translates to:
  /// **'{custom} custom · {smart} smart'**
  String playlistsCounts(int custom, int smart);

  /// Engine notice when a library scan fails.
  ///
  /// In en, this message translates to:
  /// **'Library scan failed'**
  String get noticeScanFailed;

  /// Engine notice when a second scan or ReplayGain run is requested while one is running.
  ///
  /// In en, this message translates to:
  /// **'A scan is already in progress'**
  String get noticeScanInProgress;

  /// Engine notice for a general library operation failure.
  ///
  /// In en, this message translates to:
  /// **'Library error'**
  String get noticeLibraryError;

  /// Engine notice when ReplayGain scanning completes with newly tagged tracks.
  ///
  /// In en, this message translates to:
  /// **'ReplayGain complete · {tagged} tagged'**
  String noticeReplayGainFinished(int tagged);

  /// Engine notice when ReplayGain completes with nothing new to tag.
  ///
  /// In en, this message translates to:
  /// **'ReplayGain complete · all tracks up to date'**
  String get noticeReplayGainUpToDate;

  /// Engine notice when a manual ReplayGain scan is cancelled before tagging any track.
  ///
  /// In en, this message translates to:
  /// **'ReplayGain cancelled'**
  String get noticeReplayGainCancelled;

  /// Engine notice when a manual ReplayGain scan is cancelled after tagging some tracks.
  ///
  /// In en, this message translates to:
  /// **'ReplayGain cancelled · {tagged} tagged, changes kept'**
  String noticeReplayGainCancelledPartial(int tagged);

  /// Engine notice when ReplayGain scanning fails.
  ///
  /// In en, this message translates to:
  /// **'ReplayGain scan failed'**
  String get noticeReplayGainFailed;

  /// Engine notice when the ReplayGain decoder feature is disabled.
  ///
  /// In en, this message translates to:
  /// **'ReplayGain scanner is not available in this build'**
  String get noticeReplayGainNotAvailable;

  /// Engine notice when ReplayGain finds no eligible tracks.
  ///
  /// In en, this message translates to:
  /// **'No tracks available for ReplayGain'**
  String get noticeReplayGainEmpty;

  /// Engine notice when the requested ReplayGain album no longer exists.
  ///
  /// In en, this message translates to:
  /// **'Album not found for ReplayGain'**
  String get noticeReplayGainAlbumNotFound;

  /// Engine notice when saving lyrics fails.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t save lyrics'**
  String get noticeLyricsNotSaved;

  /// Engine notice when batch lyrics fetching completes.
  ///
  /// In en, this message translates to:
  /// **'Lyrics batch complete · {saved} saved'**
  String noticeLyricsBatchFinished(int saved);

  /// Engine notice when batch lyrics fetching is cancelled.
  ///
  /// In en, this message translates to:
  /// **'Lyrics batch cancelled'**
  String get noticeLyricsBatchCancelled;

  /// Engine notice when a custom cover is applied.
  ///
  /// In en, this message translates to:
  /// **'Cover updated'**
  String get noticeCoverSet;

  /// Engine notice when setting or removing a cover fails.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t update cover'**
  String get noticeCoverFailed;

  /// Engine notice when a custom artist picture is set.
  ///
  /// In en, this message translates to:
  /// **'Artist picture updated'**
  String get noticeArtistPictureSet;

  /// Engine notice when a custom artist picture is removed.
  ///
  /// In en, this message translates to:
  /// **'Artist picture reset'**
  String get noticeArtistPictureReset;

  /// Engine notice when an online artist picture refresh succeeds.
  ///
  /// In en, this message translates to:
  /// **'Artist picture refreshed'**
  String get noticeArtistPictureRefreshed;

  /// Engine notice when online artist picture lookup finds no image.
  ///
  /// In en, this message translates to:
  /// **'No artist picture found'**
  String get noticeArtistPictureNotFound;

  /// Engine notice when artist picture lookup or write fails.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t update artist picture'**
  String get noticeArtistPictureFailed;

  /// Engine notice when cached artist pictures are cleared.
  ///
  /// In en, this message translates to:
  /// **'Artist pictures cache cleared'**
  String get noticeArtistPicturesCleared;

  /// Engine notice when a backup archive export finishes.
  ///
  /// In en, this message translates to:
  /// **'Backup exported'**
  String get noticeBackupExported;

  /// Engine notice when a playlist export finishes.
  ///
  /// In en, this message translates to:
  /// **'Playlist exported'**
  String get noticePlaylistExported;

  /// Engine notice when a backup, playlist, or history export fails.
  ///
  /// In en, this message translates to:
  /// **'Export failed'**
  String get noticeExportFailed;

  /// Engine notice when a backup archive import finishes.
  ///
  /// In en, this message translates to:
  /// **'Backup imported'**
  String get noticeBackupImported;

  /// Engine notice when a playlist is imported from M3U8 or a link.
  ///
  /// In en, this message translates to:
  /// **'Imported “{name}”'**
  String noticePlaylistImported(String name);

  /// Fallback engine notice when a playlist import finishes without a playlist name.
  ///
  /// In en, this message translates to:
  /// **'Playlist imported'**
  String get noticePlaylistImportedGeneric;

  /// Engine notice when a backup or playlist import fails.
  ///
  /// In en, this message translates to:
  /// **'Import failed'**
  String get noticeImportFailed;

  /// Engine notice when an imported archive or playlist contains no usable items.
  ///
  /// In en, this message translates to:
  /// **'Nothing to import from that file'**
  String get noticeImportEmpty;

  /// Engine notice when a second import is triggered while one is still active.
  ///
  /// In en, this message translates to:
  /// **'Another import is already running'**
  String get noticeImportInProgress;

  /// Engine notice when the active audio output device disappears.
  ///
  /// In en, this message translates to:
  /// **'Output device “{device}” disconnected'**
  String noticeOutputDeviceLost(String device);

  /// Fallback engine notice when the active audio output device disappears without a name.
  ///
  /// In en, this message translates to:
  /// **'Audio output device disconnected'**
  String get noticeOutputDeviceLostGeneric;

  /// Engine notice when switching audio output devices fails.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t switch audio output'**
  String get noticeOutputSwitchFailed;

  /// Engine notice when the audio backend reports an error.
  ///
  /// In en, this message translates to:
  /// **'Audio engine error'**
  String get noticeAudioEngineFailed;

  /// Engine notice when crossfade setup fails.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t apply crossfade'**
  String get noticeCrossfadeFailed;

  /// Engine notice when software volume adjustment is unavailable in direct output mode.
  ///
  /// In en, this message translates to:
  /// **'Volume is controlled by the DAC in bit-perfect mode'**
  String get noticeDirectVolumeLocked;

  /// Engine notice when listening history import finishes.
  ///
  /// In en, this message translates to:
  /// **'Imported {added} listens'**
  String noticeListensImported(int added);

  /// Engine notice when listening history export finishes.
  ///
  /// In en, this message translates to:
  /// **'Exported {count} listens'**
  String noticeListensExported(int count);

  /// Engine notice when listening history import fails.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t import listening history'**
  String get noticeListensImportFailed;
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
      <String>['en', 'vi'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
    case 'vi':
      return AppLocalizationsVi();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
