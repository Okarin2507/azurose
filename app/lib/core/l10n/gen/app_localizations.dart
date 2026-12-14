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
  /// **'Close full player'**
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

  /// Semantics hint of the compact cover swipe that skips to the next track (UX_SPEC §4.7).
  ///
  /// In en, this message translates to:
  /// **'Next track'**
  String get playerCoverSwipeNext;

  /// Semantics hint of the compact cover swipe that goes to the previous track (UX_SPEC §4.7).
  ///
  /// In en, this message translates to:
  /// **'Previous track'**
  String get playerCoverSwipePrevious;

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
