# Library

**Purpose.** Albums, artists and tracks (UX_SPEC §2.1 destination 1, §4.2 S2). P4 ships the
paged album grid and the album route; Artists and Tracks are P5.

**Routes.** `/library` (Albums tab), `/library/albums/:key` (opaque, percent-encoded key).

**Commands sent.** `playAlbum(key[, start][, shuffle])` → engine `Transport::PlaySource { source: Album }`
(the card, the album page's rows and play-all), `insertPlayNextAlbum` / `addAlbumToQueue` from the
Album catalogue, and `insertPlayNext(keys)` / `addToQueue(keys)` from the Track catalogue; the paged reads are
`albums_page(addedDesc, offset, limit)` and `tracks_page(Album(key), addedDesc, offset, limit)`.
The shared `AlbumCard` and `TrackRow` (from `azurose_ui`) send nothing themselves: the grid/rows
give them callbacks, and the menu entries come from `core/actions`.

**Events read.** `Transport::QueueChanged` / `CurrentChanged` (through the projection store, to
mark what plays); `Library::Changed` bumps the generation.

**Selectors.** `projectionProvider` (snapshot + events), `libraryGenerationProvider` (reload on a
rescan), `albumsProvider` (pages), `albumTracksProvider(key)` (one album's rows),
`libraryPlaybackProvider` (the play controller), `projectionProvider.select((s) => s.playback.current?.key)`
(the playing row's equalizer), `catalogueCommandsProvider` (menu commands and confirmations).

**Structure.** `application/` holds the album pager, the album track list and the play controller;
`presentation/pages` the two pages; `presentation/sections` the grid; `presentation/layouts` the tab frame. The card and row widgets are
the shared `azurose_ui` composites, and every menu is built from `core/actions`. Every user string is in `core/l10n/app_en.arb`.

**P5 TODO.** Artists list-detail, Tracks tab, filter/sort/view controls, the full album detail
(artwork header and selection bar); the album/row menus are already the §7.1 catalogue.
