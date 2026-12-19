# Playlists

**Purpose.** Favorites, custom and smart playlists (UX_SPEC §4.4 S5/S6). S5 is the master list
(three sections, create/rename, Undo-only delete, desktop drops, the header import menu). S6 is the
detail page for all three kinds: custom playlists and Favorites reorder with a drag handle and
remove rows with Undo; a smart playlist is read-only with its rules as chips and "Edit rules"; the
header has Play/Shuffle and the `PlaylistActions` overflow menu.
**Routes.** `/playlists`, `/playlists/liked`, `/playlists/custom/:id`,
`/playlists/smart/:id`. Expanded (>= 840 dp) shows S5 and S6 side by side; Compact/Medium push S6.

**Commands sent.** `collections()`, `createPlaylist`, `renamePlaylist`, `deletePlaylist`/
`deleteSmartPlaylist` (Undo snackbar from the catalogue), `saveSmartPlaylist`,
`addTracksToPlaylist`/`togglePlaylistTracks`/`removeTrackFromPlaylist` (O3 and S6),
`setPlaylistOrder`/`setLikedOrder`, `setPlaylistCover`/`removePlaylistCover`,
`exportPlaylistM3u8`/`exportPlaylistZip`, `importPlaylistM3u`, `inspectBackupZip`,
`importBackupZip`, `previewPlaylistLinkImport`/`createPlaylistFromLinkImport` (GAP-B4). A removed
S6 row's Undo adds the track back and reapplies the shown order (the engine has no slot for it).

**Events read.** `Collections::Updated`/`::LikedChanged` bump the collections generation; the
notifier re-reads. `Library::Changed` reloads every playlist's paged rows.

**Selectors.** `collectionsProvider` (AsyncNotifier keyed by the collections generation),
`playlistTracksProvider` (paged family keyed by `PlaylistRef`), `catalogueCommandsProvider`,
`playlistDetailActionsProvider`, `playlistImportActionsProvider`, the projection store.

**Structure.** `application/`: `collections_controller.dart`, `playlist_tracks_controller.dart`,
`playlist_detail_state.dart`, `playlist_detail_controller.dart`, `playlist_import_controller.dart`.
`presentation/pages` holds S5/S6, `presentation/layouts` holds `PlaylistsWideLayout`,
`presentation/sections` holds the master list, header and track list,
`presentation/widgets` the O3 picker, S7 editor, drops, link/backup import dialogs and the S6 row.
Menus come from `core/actions`; every string from the ARB pair; components are official Material.
