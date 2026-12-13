# Stats

**Purpose.** Listening statistics and recaps (UX_SPEC §2.1 destination 4, §3.1 S14/S15, §4.9).

**Routes.** `/stats`; `/stats/recap/:period` arrives with P5.

**Commands sent.** None in P4. P5 calls `stats()` and `recap(request)` after `RecapReady`.

**Events read.** `Collections::StatsUpdated` (generation bump), `History::ListensChanged`,
`History::RecapReady`.

**Selectors.** `projectionProvider` (the stats generation), then the P5 stats providers.

**Structure.** P4 has the page only; P5 adds `application/` and the chart sections.

**P5 TODO.** Overview KPIs, Tracks/Artists/Albums/History tabs, the recap story, history on/off
states (UX_SPEC §8.1).
