# Playlists

**Purpose.** Favorites, custom and smart playlists (UX_SPEC §4.4 S5/S6). WP5.6 builds the S5
master list (three sections, create/rename and Undo-only delete (§8.3, GAP-E4)), the S7 smart
editor, the O3 add-to-playlist picker and the O7 one-field dialogs; S6 detail stays the route
that P5 fills. WP5.14 makes every S5 row a desktop drop target (a smart row refuses drops).

**Routes.** `/playlists`, `/playlists/:id`.

**Commands sent.** `collections()` (favorites ids, custom playlists, smart rule sets),
`createPlaylist`, `renamePlaylist`, `deletePlaylist`/`deleteSmartPlaylist` (Undo snackbar from
the catalogue), `saveSmartPlaylist`, `addTracksToPlaylist`/`togglePlaylistTracks`/
`removeTrackFromPlaylist` (O3); desktop drops use addTracksToPlaylist and toggleLikeTracks,
`createPlaylistWithTracks` (new playlist + tracks). A dropped album resolves through
`tracksPage`; a Favorites drop toggles only unliked keys.

**Events read.** `Collections::Updated`/`::LikedChanged` bump the collections generation; the
notifier re-reads. S7 saves and S5 edits reload the same provider.

**Selectors.** `collectionsProvider` (AsyncNotifier keyed by the collections generation),
`catalogueCommandsProvider` (every edit + Undo), `dragDropActionsProvider` (drops), the
projection store's collections generation.

**Structure.** `application/collections_controller.dart`; `presentation/pages` holds S5/S6;
`presentation/widgets` holds `add_to_playlist_dialog.dart` (O3, its name dialog and the O7
field), `smart_playlist_dialog.dart` (S7 rule editor) and `playlist_drop.dart` (WP5.14 drop
handlers). Menus come from `core/actions`; every string from `app_en.arb`; components are
official Material only.
