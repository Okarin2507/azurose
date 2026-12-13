# Settings

**Purpose.** Grouped, searchable settings (UX_SPEC §2.1 destination 5, §6.1 groups, §4.8 S13).

**Routes.** `/settings`, `/settings/:group`.

**Commands sent.** None in P4. P5 sends `Settings::Save` through `saveSettings` and the
group-specific commands (output device, folders, ReplayGain, …).

**Events read.** `Settings::Saved` replaces the copy and bumps the settings generation.

**Selectors.** `projectionProvider` (settings generation), then the P5 settings provider.

**Structure.** P4 has the index and group page shells; P5 adds `application/` (the typed
settings form model) and `presentation/sections` per group.

**P5 TODO.** The 11 groups and their rows, settings search, capability-hidden rows, the
UI-state keys that never appear (`§6.6`).
