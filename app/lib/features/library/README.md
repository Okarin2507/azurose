# Library

**Purpose.** Albums, artists and tracks (UX_SPEC §2.1 destination 1, §4.2 S2). P4 ships the
paged album grid and the album route; Artists and Tracks are P5.

**Routes.** `/library` (Albums tab), `/library/albums/:key` (opaque, percent-encoded key).

**Commands sent.** `playAlbum(key[, start])` → engine `Transport::PlaySource { source: Album }`
(the card's play button and the album page's rows and play-all); the paged reads are
`albums_page(addedDesc, offset, limit)` and `tracks_page(Album(key), addedDesc, offset, limit)`.
The card itself sends nothing: the grid gives it "open" and "play" callbacks.

**Events read.** `Transport::QueueChanged` / `CurrentChanged` (through the projection store, to
mark what plays); `Library::Changed` bumps the generation.

**Selectors.** `projectionProvider` (snapshot + events), `libraryGenerationProvider` (reload on a
rescan), `albumsProvider` (pages), `albumTracksProvider(key)` (one album's rows),
`libraryPlaybackProvider` (the play controller), `playbackPositionProvider` (not used here).

**Structure.** `application/` holds the album pager, the album track list and the play controller;
`presentation/pages` the two pages; `presentation/sections` the grid; `presentation/widgets` the
card; `presentation/layouts` the tab frame. Every user string is in `core/l10n/app_en.arb`.

**P5 TODO.** Artists list-detail, Tracks tab, filter/sort/view controls, the full album detail
(artwork header, selection bar and the album menu from UX_SPEC §7.1).
