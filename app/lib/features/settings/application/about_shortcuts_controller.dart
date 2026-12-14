/// The keyboard shortcut reference data for the About page (UX_SPEC §9).
///
/// Key combinations are shortcut definitions, not prose (UX_SPEC §10.2 rule 4): they live
/// here as data, while every action label comes from ARB. The single interactive copy of
/// the map (the `?` sheet, O10) is WP5.9's; this table is the same §9 map rendered as
/// reference text, including rows whose bindings land with WP5.9.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';

/// The app version string shown on the About page.
///
/// The workspace `Cargo.toml` version is the single version source (plan §10.1) and the
/// version bump updates `app/pubspec.yaml` with it; this const mirrors that value until a
/// runtime version API exists in the app (no `package_info` dependency, §7.3). Bump it
/// together with Cargo and pubspec on every release.
const String kAzuroseVersion = '1.0.0';

/// A shortcuts table section (UX_SPEC §9.2 global, §9.2 transport, §9.3 lists).
enum ShortcutSection { global, playback, lists }

/// One shortcuts table row: key combination text plus its localized action label.
final class ShortcutRowDef {
  const ShortcutRowDef(this.keys, this.section, this.label);

  /// The key combination, e.g. `Ctrl+F`.
  final String keys;

  final ShortcutSection section;

  /// The localized action name.
  final String Function(AppLocalizations l10n) label;
}

/// The §9 shortcut rows, grouped in table order.
const List<ShortcutRowDef> aboutShortcutRows = <ShortcutRowDef>[
  ShortcutRowDef(
    'Ctrl+1 … Ctrl+5',
    ShortcutSection.global,
    shortcutLabelGoLibrary,
  ),
  ShortcutRowDef('Ctrl+,', ShortcutSection.global, shortcutLabelGoSettings),
  ShortcutRowDef(
    'Alt+1 / Alt+2 / Alt+3',
    ShortcutSection.global,
    shortcutLabelLibraryTab,
  ),
  ShortcutRowDef(
    'Ctrl+F / /',
    ShortcutSection.global,
    shortcutLabelFocusSearch,
  ),
  ShortcutRowDef(
    'F6 / Shift+F6',
    ShortcutSection.global,
    shortcutLabelFocusRegions,
  ),
  ShortcutRowDef('Q', ShortcutSection.global, shortcutLabelToggleQueuePane),
  ShortcutRowDef('L', ShortcutSection.global, shortcutLabelToggleLyricsPane),
  ShortcutRowDef('F', ShortcutSection.global, shortcutLabelToggleFullPlayer),
  ShortcutRowDef(
    'Ctrl+M',
    ShortcutSection.global,
    shortcutLabelToggleMiniPlayer,
  ),
  ShortcutRowDef('F5', ShortcutSection.global, shortcutLabelRescanLibrary),
  ShortcutRowDef('?', ShortcutSection.global, shortcutLabelShortcutsSheet),
  ShortcutRowDef('Ctrl+Q', ShortcutSection.global, shortcutLabelQuit),
  ShortcutRowDef('Alt+←', ShortcutSection.global, shortcutLabelBack),
  ShortcutRowDef('Ctrl+Z', ShortcutSection.global, shortcutLabelUndo),
  ShortcutRowDef('Esc', ShortcutSection.global, shortcutLabelCloseLayer),
  ShortcutRowDef(
    'Space / Ctrl+Space',
    ShortcutSection.playback,
    shortcutLabelPlayPause,
  ),
  ShortcutRowDef(
    '← / Ctrl+←',
    ShortcutSection.playback,
    shortcutLabelPreviousTrack,
  ),
  ShortcutRowDef(
    '→ / Ctrl+→',
    ShortcutSection.playback,
    shortcutLabelNextTrack,
  ),
  ShortcutRowDef(
    'Shift+← / Ctrl+Shift+←',
    ShortcutSection.playback,
    shortcutLabelSeekBack,
  ),
  ShortcutRowDef(
    'Shift+→ / Ctrl+Shift+→',
    ShortcutSection.playback,
    shortcutLabelSeekForward,
  ),
  ShortcutRowDef(
    '↑ / ↓ / K / J / Ctrl+↑ / Ctrl+↓',
    ShortcutSection.playback,
    shortcutLabelVolume,
  ),
  ShortcutRowDef('M', ShortcutSection.playback, shortcutLabelMute),
  ShortcutRowDef('Ctrl+S', ShortcutSection.playback, shortcutLabelShuffle),
  ShortcutRowDef('Ctrl+R', ShortcutSection.playback, shortcutLabelRepeat),
  ShortcutRowDef('Enter', ShortcutSection.lists, shortcutLabelPlayItem),
  ShortcutRowDef('Shift+Enter', ShortcutSection.lists, shortcutLabelAddToQueue),
  ShortcutRowDef('Ctrl+Enter', ShortcutSection.lists, shortcutLabelPlayNext),
  ShortcutRowDef('Alt+Enter', ShortcutSection.lists, shortcutLabelOpenItem),
  ShortcutRowDef('Ctrl+L', ShortcutSection.lists, shortcutLabelAddToFavorites),
  ShortcutRowDef('Ctrl+P', ShortcutSection.lists, shortcutLabelAddToPlaylist),
  ShortcutRowDef('Ctrl+E', ShortcutSection.lists, shortcutLabelEditTags),
  ShortcutRowDef('Delete', ShortcutSection.lists, shortcutLabelRemoveItem),
  ShortcutRowDef(
    'Shift+Delete',
    ShortcutSection.lists,
    shortcutLabelRemoveFromLibrary,
  ),
  ShortcutRowDef('Ctrl+A', ShortcutSection.lists, shortcutLabelSelectAll),
  ShortcutRowDef(
    'Menu / Shift+F10',
    ShortcutSection.lists,
    shortcutLabelContextMenu,
  ),
  ShortcutRowDef('Alt+↑ / Alt+↓', ShortcutSection.lists, shortcutLabelMoveItem),
  ShortcutRowDef('F2', ShortcutSection.lists, shortcutLabelRenamePlaylist),
];

String shortcutLabelGoLibrary(AppLocalizations l10n) =>
    l10n.settingsShortcutGoLibrary;
String shortcutLabelGoSettings(AppLocalizations l10n) =>
    l10n.settingsShortcutGoSettings;
String shortcutLabelLibraryTab(AppLocalizations l10n) =>
    l10n.settingsShortcutLibraryTabs(
      l10n.libraryAlbumsTab,
      l10n.libraryArtistsTab,
      l10n.libraryTracksTab,
    );
String shortcutLabelFocusRegions(AppLocalizations l10n) =>
    l10n.settingsShortcutFocusRegions;
String shortcutLabelFocusSearch(AppLocalizations l10n) =>
    l10n.settingsShortcutFocusSearch;
String shortcutLabelToggleQueuePane(AppLocalizations l10n) =>
    l10n.settingsShortcutToggleQueuePane;
String shortcutLabelToggleLyricsPane(AppLocalizations l10n) =>
    l10n.settingsShortcutToggleLyricsPane;
String shortcutLabelToggleFullPlayer(AppLocalizations l10n) =>
    l10n.settingsShortcutToggleFullPlayer;
String shortcutLabelToggleMiniPlayer(AppLocalizations l10n) =>
    l10n.settingsShortcutToggleMiniPlayer;
String shortcutLabelRescanLibrary(AppLocalizations l10n) =>
    l10n.settingsShortcutRescanLibrary;
String shortcutLabelShortcutsSheet(AppLocalizations l10n) =>
    l10n.settingsShortcutShortcutsSheet;
String shortcutLabelQuit(AppLocalizations l10n) => l10n.settingsShortcutQuit;
String shortcutLabelBack(AppLocalizations l10n) => l10n.settingsShortcutBack;
String shortcutLabelUndo(AppLocalizations l10n) => l10n.settingsShortcutUndo;
String shortcutLabelCloseLayer(AppLocalizations l10n) =>
    l10n.settingsShortcutCloseLayer;
String shortcutLabelPlayPause(AppLocalizations l10n) =>
    l10n.settingsShortcutPlayPause;
String shortcutLabelPreviousTrack(AppLocalizations l10n) =>
    l10n.settingsShortcutPreviousTrack;
String shortcutLabelNextTrack(AppLocalizations l10n) =>
    l10n.settingsShortcutNextTrack;
String shortcutLabelSeekBack(AppLocalizations l10n) =>
    l10n.settingsShortcutSeekBack;
String shortcutLabelSeekForward(AppLocalizations l10n) =>
    l10n.settingsShortcutSeekForward;
String shortcutLabelVolume(AppLocalizations l10n) =>
    l10n.settingsShortcutVolumeUpDown;
String shortcutLabelMute(AppLocalizations l10n) => l10n.settingsShortcutMute;
String shortcutLabelShuffle(AppLocalizations l10n) =>
    l10n.settingsShortcutShuffle;
String shortcutLabelRepeat(AppLocalizations l10n) =>
    l10n.settingsShortcutRepeat;
String shortcutLabelPlayItem(AppLocalizations l10n) =>
    l10n.settingsShortcutPlayItem;
String shortcutLabelAddToQueue(AppLocalizations l10n) =>
    l10n.settingsShortcutAddToQueue;
String shortcutLabelPlayNext(AppLocalizations l10n) =>
    l10n.settingsShortcutPlayNext;
String shortcutLabelOpenItem(AppLocalizations l10n) =>
    l10n.settingsShortcutOpenItem;
String shortcutLabelAddToFavorites(AppLocalizations l10n) =>
    l10n.settingsShortcutAddToFavorites;
String shortcutLabelAddToPlaylist(AppLocalizations l10n) =>
    l10n.settingsShortcutAddToPlaylist;
String shortcutLabelEditTags(AppLocalizations l10n) =>
    l10n.settingsShortcutEditTags;
String shortcutLabelRemoveItem(AppLocalizations l10n) =>
    l10n.settingsShortcutRemoveItem;
String shortcutLabelRemoveFromLibrary(AppLocalizations l10n) =>
    l10n.settingsShortcutRemoveFromLibrary;
String shortcutLabelSelectAll(AppLocalizations l10n) =>
    l10n.settingsShortcutSelectAll;
String shortcutLabelContextMenu(AppLocalizations l10n) =>
    l10n.settingsShortcutContextMenu;
String shortcutLabelMoveItem(AppLocalizations l10n) =>
    l10n.settingsShortcutMoveItemUpDown(
      l10n.settingsShortcutMoveItemUp,
      l10n.settingsShortcutMoveItemDown,
    );
String shortcutLabelRenamePlaylist(AppLocalizations l10n) =>
    l10n.settingsShortcutRenamePlaylist;
