# Library

**Purpose.** Albums · Artists · Tracks tabs with filter, chips, sort and grid/list (UX_SPEC §4.2 S2), album and artist detail (S3/S4), desktop multi-select with its contextual bar, and the empty/no-matches/scan states (§8). Play all always sends a key-based `TrackScope`; Dart never loads every track key for it.

**Routes.** `/library` (`?tab=artists|tracks`), `/library/albums/:key`, `/library/artists/:key` (opaque, percent-encoded keys).

**Commands sent.** `playScope`/`playNextScope`/`addScopeToQueue` (toolbar, selection, artist), `playAlbum` (cards/rows), `scanReplayGainAlbum` (album menu, GAP-E7), `rescanLibrary`/`cancelScan`, `pickMusicFolders` + `scanFolders` (the empty states' "Add music", WP5.13; iOS asks for folders or files first and uses `IosPlatform.pickIosMusicFolders` / `pickIosMusicFiles`, WP9.7; files land in Documents, which `rescanLibrary` also registers as a library folder on iOS), artist-picture change/reset/refresh (GAP-B3; Change uses the portal image picker), `setAlbumCoverFromUrls`/`setAlbumCoverFromFile`/`resetAlbumCover` (O5 cover picker, WP5.6), `pruneMissing` (O9 Review), `deleteAlbums` (§8.3), `saveTags` (O5 from rows), `pickCoverImage`. Paged reads: `albums_page`/`artists_page`/`tracks_page` with the tab's sort and `AlbumFilter`/`ArtistFilter`/`TrackFilter`.

**Events read.** `Library::Changed` (generation reloads), `ScanProgress`/`ScanFinished` (banner, via the projection store), `ArtistPictureChanged` (live header picture), playback current key (playing row only).

**Selectors.** `albumsProvider`, `artistsProvider`, `tracksProvider` (per-tab query in state), `albumTracksProvider(key)`, `artistAlbumsProvider(key)`, `artistMostPlayedProvider(key)`/`artistTracksProvider(key)`, `artistPictureProvider(key)`, `libraryPlaybackProvider`, `artistPictureCommandsProvider`, `coverPickerActionsProvider`, `catalogueCommandsProvider` (menus), `libraryGenerationProvider`, `projectionProvider.missingTracks` (banner host).

**Structure.** `application/` holds the paged query notifiers, selection logic and playback/picture commands; `presentation/pages` the three pages, `presentation/layouts` the tab frame, `presentation/sections` tab toolbars/bodies and detail blocks, `presentation/widgets` toolbar, selection bar, the shared empty state and entry rows. Album cards and album track rows are desktop drag sources (WP5.14): a selected row drags the whole selection. The scan banner moved to the shell in WP5.13 (§8.4 global state). Shared composites come from `azurose_ui`; every menu from `core/actions`; every string from `app_en.arb`. The O9 banner/dialog and the O5 cover picker live in `presentation/widgets/`; the shell mounts the banner.

**WP5.15b.** A Tracks row shows (+pl) on hover/focus (T3b = 2 steps), and the Tracks selection bar has its own Add to playlist button plus the now-ungapped favorites/playlist/tag menu entries (T3c = 2 steps). Both open the O3 picker through the playlists barrel; tags use the O5 editor.
