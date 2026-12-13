# Playlists

**Purpose.** Favorites, custom and smart playlists (UX_SPEC §2.1 destination 2, §3.1 S5/S6).

**Routes.** `/playlists`, `/playlists/:id`.

**Commands sent.** None in P4. P5 adds `Collections::CreatePlaylist`, `RenamePlaylist`,
`DeletePlaylist` / `DeleteSmartPlaylist` with the engine undo token, `SaveSmartPlaylist`, the
playlist queries and M3U/ZIP import.

**Events read.** `Collections::Updated` and `::LikedChanged` bump the collections generation, so
a P5 list refetches `collections()`.

**Selectors.** `projectionProvider` (the collections generation will gate the fetch).

**Structure.** P4 has the pages only; P5 fills `application/` (collections list, playlist editor)
and `presentation/sections`/`layouts` with the master-detail layout.

**P5 TODO.** Master-detail with the ≥720 dp rule (UX_SPEC §2.2), the full action catalogue,
Undo snackbars (the catalogue now exposes delete + Undo), import entry points.
