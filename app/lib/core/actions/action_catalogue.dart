/// The action catalogue: one list, every surface (§3.7 principle 9, UX_SPEC §7).
///
/// This file holds the **player** and **app** groups of UX_SPEC §7.1, which the shortcut layer
/// and the future `?` sheet share. The item catalogues live beside it: `TrackActions`,
/// `AlbumActions`, `ArtistActions`, `PlaylistActions` and `QueueActions` define their entries,
/// order, shortcuts and command builders, and `catalogue_menu.dart` renders them.
///
/// `ActionSpec` here carries no behaviour: `app/shortcuts/` maps each shortcut to an `Intent`, and
/// the item catalogues call `CatalogueCommands` instead of the bridge.
library;

/// Which UX_SPEC §7.1 table an entry comes from.
enum ActionGroup { player, app }

/// One catalogue entry.
final class ActionSpec {
  const ActionSpec({
    required this.id,
    required this.group,
    required this.labelKey,
    this.tier1,
    this.tier2,
  });

  /// Stable id, also used by the future shortcuts sheet.
  final String id;
  final ActionGroup group;

  /// The ARB key of its label (or tooltip base) in `core/l10n/app_en.arb`.
  final String labelKey;

  /// The plain key from the spec; it works while focus is on the shell (UX_SPEC §9.1).
  final String? tier1;

  /// The chord that also works from lists and grids.
  final String? tier2;
}

/// The P4 subset of UX_SPEC §7.1.
abstract final class ActionCatalogue {
  /// Player and output actions (UX_SPEC §7.1 "Player and output").
  static const List<ActionSpec> player = <ActionSpec>[
    ActionSpec(
      id: 'transport.playPause',
      group: ActionGroup.player,
      labelKey: 'playerPlay',
      tier1: 'Space',
      tier2: 'Ctrl+Space',
    ),
    ActionSpec(
      id: 'transport.previous',
      group: ActionGroup.player,
      labelKey: 'playerPrevious',
      tier1: '←',
      tier2: 'Ctrl+←',
    ),
    ActionSpec(
      id: 'transport.next',
      group: ActionGroup.player,
      labelKey: 'playerNext',
      tier1: '→',
      tier2: 'Ctrl+→',
    ),
    ActionSpec(
      id: 'transport.seekBackward',
      group: ActionGroup.player,
      labelKey: 'playerSeek',
      tier1: 'Shift+←',
      tier2: 'Ctrl+Shift+←',
    ),
    ActionSpec(
      id: 'transport.seekForward',
      group: ActionGroup.player,
      labelKey: 'playerSeek',
      tier1: 'Shift+→',
      tier2: 'Ctrl+Shift+→',
    ),
    ActionSpec(
      id: 'transport.shuffle',
      group: ActionGroup.player,
      labelKey: 'playerShuffle',
      tier2: 'Ctrl+S',
    ),
    ActionSpec(
      id: 'transport.repeat',
      group: ActionGroup.player,
      labelKey: 'playerRepeat',
      tier2: 'Ctrl+R',
    ),
    ActionSpec(
      id: 'audio.volumeUp',
      group: ActionGroup.player,
      labelKey: 'playerVolume',
      tier1: '↑',
      tier2: 'Ctrl+↑',
    ),
    ActionSpec(
      id: 'audio.volumeDown',
      group: ActionGroup.player,
      labelKey: 'playerVolume',
      tier1: '↓',
      tier2: 'Ctrl+↓',
    ),
    ActionSpec(
      id: 'audio.mute',
      group: ActionGroup.player,
      labelKey: 'playerMute',
      tier1: 'M',
    ),
    ActionSpec(
      id: 'app.toggleQueue',
      group: ActionGroup.app,
      labelKey: 'paneUpNext',
      tier1: 'Q',
    ),
    ActionSpec(
      id: 'app.toggleLyrics',
      group: ActionGroup.app,
      labelKey: 'paneLyrics',
      tier1: 'L',
    ),
    ActionSpec(
      id: 'app.toggleFullPlayer',
      group: ActionGroup.app,
      labelKey: 'playerFull',
      tier1: 'F',
    ),
  ];

  /// App actions (UX_SPEC §7.1 "App").
  static const List<ActionSpec> app = <ActionSpec>[
    ActionSpec(
      id: 'app.focusSearch',
      group: ActionGroup.app,
      labelKey: 'searchHint',
      tier1: '/',
      tier2: 'Ctrl+F',
    ),
    ActionSpec(
      id: 'app.goToLibrary',
      group: ActionGroup.app,
      labelKey: 'navLibrary',
      tier2: 'Ctrl+1',
    ),
    ActionSpec(
      id: 'app.goToPlaylists',
      group: ActionGroup.app,
      labelKey: 'navPlaylists',
      tier2: 'Ctrl+2',
    ),
    ActionSpec(
      id: 'app.goToSearch',
      group: ActionGroup.app,
      labelKey: 'navSearch',
      tier2: 'Ctrl+3',
    ),
    ActionSpec(
      id: 'app.goToStats',
      group: ActionGroup.app,
      labelKey: 'navStats',
      tier2: 'Ctrl+4',
    ),
    ActionSpec(
      id: 'app.goToSettings',
      group: ActionGroup.app,
      labelKey: 'navSettings',
      tier2: 'Ctrl+5',
    ),
    ActionSpec(
      id: 'app.back',
      group: ActionGroup.app,
      labelKey: 'backTo',
      tier2: 'Alt+←',
    ),
    ActionSpec(
      id: 'library.rescan',
      group: ActionGroup.app,
      labelKey: 'libraryRetry',
      tier1: 'F5',
    ),
    ActionSpec(
      id: 'app.shortcutsSheet',
      group: ActionGroup.app,
      labelKey: 'shortcutsSheet',
      tier1: '?',
    ),
  ];
}
