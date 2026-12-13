# Search

**Purpose.** Global search with grouped results and recent searches (UX_SPEC §2.1 destination 3,
§2.5, §4.5 S8, §5.5, §8.1 S8, §9.3). The YTM group/chip slots (§2.6) stay reserved and hidden.

**Routes.** `/search`. On wide windows the title-bar field owns the query and this page shows
the results; on Compact the field is at the top of the page and autofocused.

**Commands sent.** Paged read `search(query)` (capped hits from Rust, never in Dart), plus the
catalogue dispatch for activations: `playTracks` (search source, from the tapped/entered track),
`playAlbum`, `playScope` (artist/playlist), `insertPlayNext`/`addToQueue` and their album/scope
variants. Recent searches persist via `uiState`/`setUiState` (`ui.search.recents`, GAP-U1).

**Events read.** `Library::Changed` and collections changes (the cached answer re-runs, so
stale playlist hits drop out), playback current key (the playing row glyph only).

**Selectors.** `searchControllerProvider` (query, debounced results, type filter, expanded
groups, recents), `searchFocusProvider` / `searchResultsFocusProvider` (the focus counters the
title bar and page use to hand focus across §2.5's two field homes).

**Structure.** `application/` holds the debounced search notifier and the activation dispatch;
`presentation/layouts` the field/results frame with keyboard traversal, `presentation/sections`
the chips, groups, states and recents, `presentation/widgets` the four hit tiles. All menus come
from `core/actions`; every hit activates through `CatalogueCommands`.
