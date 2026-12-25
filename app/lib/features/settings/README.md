# Settings

**Purpose.** Grouped, searchable settings with the PEQ equalizer editor and About
(UX_SPEC §2.1 destination 5, §4.8 S13, §6 settings map, §9 shortcuts).

**Routes.** `/settings`, `/settings/:group` (the eleven groups of UX_SPEC §6.1).

**Commands sent.** WP5.6 adds `startLyricsBatch`/`cancelLyricsBatch` (O6) from Online
sources. `Settings::Update` via `saveSettings`; dedicated commands for the engine-owned
fields (`setReplayGain`, `setCrossfadeSeconds`, `setEqEnabled`, `selectOutput`); PEQ
apply/save/delete/import/export; library folder, scan, ReplayGain and cover actions;
backup and history import/export/clear — all through `Bridge`. File choices use the
portal pickers (WP5.8), or the iOS document picker behind the same bridge calls (WP9.6), with
the typed-path dialog as the no-portal fallback
(`PickerUnavailable`); iOS Library uses `IosPlatform.pickIosMusicFolders` and
`pickIosMusicFiles` (files land in Documents, which is then scanned) with Files-app guidance (WP9.7). iOS lists the folders by name (`libraryFolderLabel`), the Azurose folder cannot be removed, and removing another also calls `forgetIosMusicFolder` (ADR 0002). The Language row is UI state, not a Settings field: it patches
`ui.locale` through `setUiState` (GAP-U1, WP5.17), in Appearance.

**Events read.** `Settings::Saved` (a settings-generation bump in the projection store)
re-reads the settings; device and Direct events feed the audio group and disable the PEQ
editor while direct output is active (D-28); Discord status the integrations.

**Selectors.** `settingsControllerProvider` (the whole struct, optimistic saves),
`peqControllerProvider` (draft, profiles, Rust curve), `appLanguageProvider` (the live
`ui.locale`), `capabilitiesProvider` and `snapshotProvider` drive visibility and search.

**Structure.** `application/` holds the row catalogue + search, the settings controller,
the PEQ controller with its pure state (D-28) and About data; `presentation/` holds the
page, layouts, sections and row/graph/dialog widgets.

**P5 TODO.** O6 batch-lyrics/O9 missing-tracks dialogs (WP5.6), Android USB rows (P6), YTM (P10). The `?` sheet and About table share `aboutShortcutRows` (WP5.9).
