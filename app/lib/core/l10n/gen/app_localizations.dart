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
