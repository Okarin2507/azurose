import 'package:flutter/widgets.dart';

/// The Material Symbols Rounded glyphs bundled with this package.
///
/// The font is a subset: only the glyphs listed in `tool/symbols.txt` exist, and
/// each constant here uses that glyph's codepoint. Adding an icon means adding a
/// line to `tool/symbols.txt`, rerunning `tool/subset_symbols.sh` and adding the
/// constant; `test/icons/azurose_icons_test.dart` fails if the constants and
/// the list drift apart.
///
/// Use these constants everywhere instead of `Icons.*`: the built-in Material
/// Icons font is a different set and is not styled for the Expressive theme.
@staticIconProvider
abstract final class AzuroseIcons {
  /// The font family declared in this package's `pubspec.yaml`.
  static const String _family = 'MaterialSymbolsRounded';

  /// The package that bundles [_family].
  static const String _package = 'azurose_ui';

  // Navigation (adaptive scaffold destinations)
  static const IconData home = IconData(
    0xe9b2,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData libraryMusic = IconData(
    0xe030,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData search = IconData(
    0xef7a,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData settings = IconData(
    0xe8b8,
    fontFamily: _family,
    fontPackage: _package,
  );
  // Player controls (§3.6 component mapping)
  static const IconData playArrow = IconData(
    0xe037,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData pause = IconData(
    0xe034,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData skipNext = IconData(
    0xe044,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData skipPrevious = IconData(
    0xe045,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData shuffle = IconData(
    0xe043,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData repeat = IconData(
    0xe040,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData repeatOne = IconData(
    0xe041,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData volumeUp = IconData(
    0xe050,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData volumeOff = IconData(
    0xe04f,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData volumeMute = IconData(
    0xe04e,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData favorite = IconData(
    0xe87e,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData queueMusic = IconData(
    0xe03d,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData lyrics = IconData(
    0xec0b,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData equalizer = IconData(
    0xe01d,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData playlistPlay = IconData(
    0xe05f,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData subtitles = IconData(
    0xe048,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData fullscreen = IconData(
    0xe5d0,
    fontFamily: _family,
    fontPackage: _package,
  );
  // Library and lists
  static const IconData album = IconData(
    0xe019,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData folderOpen = IconData(
    0xe2c8,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData sort = IconData(
    0xe164,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData refresh = IconData(
    0xe5d5,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData add = IconData(
    0xe145,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData moreVert = IconData(
    0xe5d4,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData musicNote = IconData(
    0xe405,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData musicNote2 = IconData(
    0xfffd8,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData history = IconData(
    0xe8b3,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData person = IconData(
    0xf0d3,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData tune = IconData(
    0xe429,
    fontFamily: _family,
    fontPackage: _package,
  );
  // Settings and appearance
  static const IconData palette = IconData(
    0xe40a,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData darkMode = IconData(
    0xe51c,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData lightMode = IconData(
    0xe518,
    fontFamily: _family,
    fontPackage: _package,
  );
  // Common chrome
  static const IconData arrowBack = IconData(
    0xe5c4,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData chevronRight = IconData(
    0xe5cc,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData check = IconData(
    0xe668,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData close = IconData(
    0xe5cd,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData delete = IconData(
    0xe92e,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData dragIndicator = IconData(
    0xe945,
    fontFamily: _family,
    fontPackage: _package,
  );
  // Shell chrome (WP5.1: borderless title bar, rail menu, output chip)
  static const IconData menu = IconData(
    0xe5d2,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData minimize = IconData(
    0xe931,
    fontFamily: _family,
    fontPackage: _package,
  );
  /// A square: the window-maximise glyph. Material's own `maximize` glyph is only
  /// a line along the top edge.
  static const IconData cropSquare = IconData(
    0xe3c6,
    fontFamily: _family,
    fontPackage: _package,
  );

  /// Two overlapping squares: the window-restore glyph (WP5.1 title bar).
  static const IconData filterNone = IconData(
    0xe3e0,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData speaker = IconData(
    0xe32d,
    fontFamily: _family,
    fontPackage: _package,
  );
  // Desktop UI polish (WP5.19: playlist add, fullscreen open/close)
  static const IconData playlistAdd = IconData(
    0xe03b,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData openInFull = IconData(
    0xf1ce,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData keyboardArrowDown = IconData(
    0xe313,
    fontFamily: _family,
    fontPackage: _package,
  );
  static const IconData smartDisplay = IconData(
    0xf06a,
    fontFamily: _family,
    fontPackage: _package,
  );

  /// Every bundled glyph, keyed by its Material Symbols name (the first column
  /// of `tool/symbols.txt`).
  ///
  /// For tools and tests that must cover the whole subset, such as the sync test
  /// and icon previews. Screens use the named constants above.
  static const Map<String, IconData> all = <String, IconData>{
    'home': home,
    'library_music': libraryMusic,
    'search': search,
    'settings': settings,
    'play_arrow': playArrow,
    'pause': pause,
    'skip_next': skipNext,
    'skip_previous': skipPrevious,
    'shuffle': shuffle,
    'repeat': repeat,
    'repeat_one': repeatOne,
    'volume_up': volumeUp,
    'volume_off': volumeOff,
    'volume_mute': volumeMute,
    'favorite': favorite,
    'queue_music': queueMusic,
    'lyrics': lyrics,
    'equalizer': equalizer,
    'playlist_play': playlistPlay,
    'subtitles': subtitles,
    'fullscreen': fullscreen,
    'album': album,
    'folder_open': folderOpen,
    'sort': sort,
    'refresh': refresh,
    'add': add,
    'more_vert': moreVert,
    'music_note': musicNote,
    'music_note_2': musicNote2,
    'history': history,
    'person': person,
    'tune': tune,
    'palette': palette,
    'dark_mode': darkMode,
    'light_mode': lightMode,
    'arrow_back': arrowBack,
    'chevron_right': chevronRight,
    'check': check,
    'close': close,
    'delete': delete,
    'drag_indicator': dragIndicator,
    'menu': menu,
    'minimize': minimize,
    'crop_square': cropSquare,
    'filter_none': filterNone,
    'speaker': speaker,
    'playlist_add': playlistAdd,
    'open_in_full': openInFull,
    'keyboard_arrow_down': keyboardArrowDown,
    'smart_display': smartDisplay,
  };
}
