# Search

**Purpose.** Global search with grouped results and recent searches (UX_SPEC §2.1 destination 3,
§2.5, §4.5 S8).

**Routes.** `/search`. On wide windows the field lives in the title bar and this destination
shows the results (P5).

**Commands sent.** None in P4. P5 calls `search(query)` (capped hits from Rust, never in Dart).

**Events read.** None directly; `Library::Changed` invalidates cached results.

**Selectors.** `searchFocusProvider` (the focus request counter).

**Structure.** P4 ships the page with the field; P5 adds `application/search_controller.dart`,
the grouped result sections and the recent searches.

**P5 TODO.** Debounced type-ahead (≤50 ms target), grouped results, `Ctrl+F`/`/` from the title
bar, recent searches.
