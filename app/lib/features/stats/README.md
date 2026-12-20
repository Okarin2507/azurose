# Stats

**Purpose.** Listening statistics and recaps (UX_SPEC §2.1 destination 4, §3.1 S14/S15, §4.9):
one time control (rolling ranges or a picked month/year chip), Overview/Tracks/Artists/
Albums/History tabs, KPI tiles, `CustomPainter` bar charts, and the fullscreen recap story.

**Routes.** `/stats`; `/stats/recap/:period` (`m2026-03`, `y2026`, `week`, `4w`, `6m`,
`lifetime`, optional `?fromDue=1`) as a fullscreen dialog page.

**Commands sent.** `computeRecap` + `recapSummary` (off-thread aggregation in Rust),
`markRecapSeen`, `importListens`/`exportListens`/`clearListens`/`clearListensSource`,
`settings()`+`saveSettings` (turn history on), `playTracks` (a ranked track row),
`trackCoverPath` (ranked covers). No bridge call from a widget.

**Events read.** `History::ListensChanged` (reload), `History::RecapReady` (summary lands),
`History::RecapDue` (due card), `History::ListenImportDone` (banner clears, report shows);
settings generation (history on/off flag).

**Selectors.** `statsControllerProvider` (page state), `recapControllerProvider` (story,
family by period), `projectionProvider` (history events above).

**Structure.** `application/` two controllers; `presentation/layouts` the page frame;
`sections/` header, body, overview, rankings, history and the story;
`widgets/` KPI grid, pane switcher, bar chart + chart data, ranked rows, due card, dialogs, formatting.
