# Settings

**Purpose.** Grouped, searchable settings with the PEQ equalizer editor and About
(UX_SPEC §2.1 destination 5, §4.8 S13, §6 settings map, §9 shortcuts).

**Routes.** `/settings`, `/settings/:group` (playback, audio, equalizer, library,
appearance, online, integrations, history, backup, advanced, about).

**Commands sent.** `Settings::Update` via `saveSettings`; dedicated commands for the
engine-owned fields (`setReplayGain`, `setCrossfadeSeconds`, `setEqEnabled`,
`selectOutput`); PEQ apply/save/delete/import/export; library folder, scan, ReplayGain
and cover actions; backup and history import/export/clear — all through `Bridge`.
File choices use the portal pickers (WP5.8: `pickFolders`/`pickMusicFiles`,
backup/history/PEQ import + export) with the typed-path dialog as the no-portal
fallback (`PickerUnavailable` from the controller).

**Events read.** `Settings::Saved` (as a settings-generation bump in the projection
store) re-reads the settings; device and Direct events feed the audio group, Discord
status the integrations group.

**Selectors.** `settingsControllerProvider` (the whole settings struct, optimistic
saves), `peqControllerProvider` (draft, profiles, Rust curve), `capabilitiesProvider`
and `snapshotProvider` (platform state) drive catalogue visibility and search.

**Structure.** `application/` holds the row catalogue + search, the settings and PEQ
controllers and the About shortcut data; `presentation/` holds the page, wide/compact
layouts, one section per group, and the row/graph/dialog widgets.

**P5 TODO.** The O6 batch-lyrics and O9 missing-tracks dialogs (WP5.6), the `?`
shortcuts sheet generation (WP5.9), Android USB rows (P6), and everything YTM (P10).
