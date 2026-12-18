# Azurose — UX Spec (WP4.9)

> **Status:** **approved by the owner at gate G2 (2026-12-13)** · **Written:** 2026-12-13
> **Built on:** `docs/UX_AUDIT.md` (WP4.8, the evidence base) and `docs/FLUTTER_MIGRATION_PLAN.md` §3.6 (Material 3
> Expressive, official components only), §3.7 (UX track), §3.8 (code layout).
> **Owner approval:** given at **gate G2** on 2026-12-13: every `UX-D` decision (§14) and the recommended option of each
> §13 item stand as written; Q-D3 is decided (§13). This file is now coordinator-owned (plan §0 rule 4). P5 and P6 work packages (WPs) read it instead of inventing UX
> (plan §0 rule 8, R-18): if a screen state or an action is missing here, stop and ask.
> Tracked in git; the repository is public, so every name and number in examples is synthetic.

---

## Table of contents

1. [How to read this spec](#1-how-to-read-this-spec)
2. [Information architecture and navigation](#2-information-architecture-and-navigation)
3. [Screen inventory](#3-screen-inventory)
4. [Layouts: Expanded and Compact wireframes](#4-layouts-expanded-and-compact-wireframes)
5. [Flows for the four pain points and the acceptance metrics](#5-flows-for-the-four-pain-points-and-the-acceptance-metrics)
6. [Final settings map](#6-final-settings-map)
7. [Action catalogue](#7-action-catalogue)
8. [States catalogue](#8-states-catalogue)
9. [Keyboard map](#9-keyboard-map)
10. [UX copy rules](#10-ux-copy-rules)
11. [Disposition of the §3.7 proposals](#11-disposition-of-the-37-proposals)
12. [Audit question map (Q-IDs)](#12-audit-question-map-q-ids)
13. [Open for the owner](#13-open-for-the-owner)
14. [Decisions (approved at G2)](#14-decisions-approved-at-g2)
15. [Engine, core and bridge gaps](#15-engine-core-and-bridge-gaps)
16. [Mapping to work packages](#16-mapping-to-work-packages)

---

## 1. How to read this spec

### 1.1 Scope and sources

- **In scope:** iced 1.0.0 parity (Appendix B of the plan) plus the §3.7 proposals that §11 accepts. No feature beyond
  those. YouTube Music (YTM) is P10: its slots are reserved here (§2.6) and hidden until then.
- **Reference layout:** Expanded/Large on desktop (plan D-16). Compact is derived from it. Every compact layout says
  what is dropped, moved or collapsed.
- **Components:** only the official `material_ui` components of plan §3.6, with the Expressive style variant. Where
  §3.6 names a baseline placeholder (`NavigationRail`, `FilledButton` + `MenuAnchor`, a surface container, `Slider`,
  `LinearProgressIndicator`) the wireframes use that name. **No split button, docked toolbar, wavy progress or FAB
  menu appears anywhere in this spec.** Widgets that need a custom painter (cover, lyrics view, PEQ graph, charts,
  recap, title bar) are the ones plan §3.6 allows.
- **Evidence tags** in this file reuse the audit's: **[O]** observed, **[S]** source, **[R]** repo screenshot, **[I]**
  inferred (all Compose numbers are **[I]**).
- **Frames:** `docs/ux-audit/iced-NN-*.png` are cited as `iced-NN`, for example `iced-12` is
  `docs/ux-audit/iced-12-queue-popup.png`. They show the iced layout being replaced, not the target.

### 1.2 Identifiers

| Prefix | Meaning |
|---|---|
| `UX-D<n>` | A decision made in this spec, listed with its rejected alternatives in §14. Pending owner approval at G2. |
| `GAP-<area><n>` | Something the spec needs that no engine command, query, core function or bridge function provides today (§15). Every action that depends on one says so with **GAP-…**. Nothing in this spec invents a command and writes it as if it existed. |
| `Q-…` | An open question from `docs/UX_AUDIT.md` §8. §12 maps each one to a decision or to §13. |
| `S<n>` | A screen id from §3. |
| `T1`–`T7` | The §3.7 metric tasks, as numbered in `docs/UX_AUDIT.md` §6. |

### 1.3 Size classes (plan §3.6)

| Class | Width | Short name used below |
|---|---|---|
| Compact | < 600 dp | **Compact** |
| Medium | 600–839 dp | **Medium** |
| Expanded | 840–1199 dp | **Expanded** |
| Large | ≥ 1200 dp | **Large** |

"Wide" means Expanded or Large. Wireframes are drawn at 1200×800 (Expanded/Large reference) and 390×844 (Compact).
Medium follows Expanded with the differences listed in §2.2. A desktop window may be resized through every class; the
layout follows the window width, not the platform (plan §3.6).

### 1.4 What a "step" is

Same convention as the audit (§6 there): one click, key chord, drag or tap is one step; typing is reported as **type**;
a scroll needed to find a control is **scroll**. The targets in §5 are counted the same way, so they compare with the
baselines.

### 1.5 Component and layout conventions in the wireframes

```
[ Label ]      button (FilledButton / FilledButton.tonal / OutlinedButton / TextButton)
( icon )       IconButton (Expressive); every one has a Tooltip with its shortcut on desktop
[x] / [ ]      Checkbox / Switch      (•) / ( )  Radio / SegmentedButton selection
[ text.... v]  DropdownMenu           < chip >   FilterChip / ChoiceChip / ActionChip
▸ ⋮            MenuAnchor submenu / overflow menu     ░░░  Slider or LinearProgressIndicator track
```

---

## 2. Information architecture and navigation

### 2.1 Destinations (final)

One IA on every platform (plan principle 2): the same five destinations, in the same order, with the same names and
icons (Material Symbols Rounded). Only the container changes with the size class.

| # | Destination | Icon | Contains | Shortcut |
|---|---|---|---|---|
| 1 | **Library** | `library_music` | In-page tabs **Albums · Artists · Tracks**; each with filter, sort, view mode. Album, artist and track detail are routes under it. | `Ctrl+1` |
| 2 | **Playlists** | `queue_music` | Favorites, custom playlists, smart playlists; playlist detail; import entry points | `Ctrl+2` |
| 3 | **Search** | `search` | Global search with grouped results and recent searches | `Ctrl+3`; `Ctrl+F` or `/` focuses the field |
| 4 | **Stats** | `monitoring` | Listening statistics, recaps. **Always present** (UX-D1) | `Ctrl+4` |
| 5 | **Settings** | `settings` | Grouped settings with search | `Ctrl+5` or `Ctrl+,` |

- **Now playing is not a destination.** It is a persistent layer (§2.4): the player bar, the supporting pane, the full
  player and, on Compact, the mini player.
- **No sixth destination, ever.** YTM is a source, not a destination (O-17, §2.6). Stats never leaves the bar when a
  setting changes (this was audit finding A-N1).
- Names are fixed ARB strings (`nav_library`, `nav_playlists`, `nav_search`, `nav_stats`, `nav_settings`).

### 2.2 Navigation per size class

| Class | Navigation | Where the five destinations sit | Player | Search entry | Supporting pane |
|---|---|---|---|---|---|
| **Compact** < 600 | `NavigationBar`, 5 items, labels always shown | Bar items 1–5 in the order of §2.1 | **Mini player** (64 dp surface) above the bar; full player is a full-screen route | Destination 3, field autofocused | None. Queue, lyrics, audio are tabs of the full player |
| **Medium** 600–839 | `NavigationRail`, icons with the label of the selected item (`labelType: selected`) | Items 1–4 top, **Settings pinned to the rail footer** (still last) | Bottom **player bar**, condensed (§4.1) | Destination 3; on desktop also the title-bar field | None. Queue and lyrics open the full player |
| **Expanded** 840–1199 | `NavigationRail`, labels always shown (`labelType: all`) | Items 1–4 top, Settings in the footer | Bottom **player bar** | Title-bar field **and** destination 3 | **"Up next \| Lyrics" pane**, 360 dp, right side, toggled by `Q` / `L` |
| **Large** ≥ 1200 | `NavigationRail(extended: true)` (icon + label side by side, 220 dp); a menu `IconButton` at the top of the rail collapses it to the 80 dp Expanded rail (UX-D2); **auto-collapses while the pane is open** (rule below) | Same as Expanded | Bottom **player bar** | Same as Expanded | Same pane, 360 dp |

- **Rule for the pane.** The pane takes 360 dp from the content area. The content area keeps at least 480 dp; below
  that the pane opens over the content as a modal side sheet instead of pushing it (this happens only in an Expanded
  window narrower than about 920 dp: 80 dp rail + 360 dp pane + 480 dp).
- **Rail and pane together (UX-D30).** While the pane is open the Large **extended rail collapses to 80 dp** (a temporary
  state: it does not write `SidebarVisible`, and the rail expands again when the pane closes). Content width with the pane
  open is therefore `window − 440 dp`: 760 dp at 1200 dp. List-detail (S2b, S5) needs a content area ≥ 720 dp, so **with
  the pane open it applies only from a 1160 dp window**. In an Expanded window narrower than 1160 dp the pane being open
  makes S2b and S5 fall back to the pushed-page layout (master list full width; opening an item pushes its page); the
  selected artist or playlist stays selected and the detail pane returns when the pane closes or the window grows.
- **Window minimum on desktop:** 480×560 dp, so a narrowed window drops cleanly into Compact (UX-D3). The iced minimum
  of 900×700 is not kept. This goes **beyond iced parity** and is listed in §11 for the owner's approval.
- **Persisted UI state:** the extended/collapsed state of the Large rail is the existing `SidebarVisible` key
  (UX-D2 repurposes the dead key as UI state, §6.6).

### 2.3 Routes, back and Esc (Q-N3, UX-D4)

Routes are declared once in the planned router file (`app/router.dart` in plan §3.8, O-16, not yet created). Top-level destinations are sibling routes
(`/library`, `/playlists`, `/search`, `/stats`, `/settings`); detail screens are children (`/library/albums/:key`,
`/library/artists/:key`, `/playlists/:id`, `/settings/:group`, and so on). Album and artist keys contain the separator
U+001F, so `:key` is always the **percent-encoded** key (`Uri.encodeComponent`), decoded by the route.

**One back rule on every platform (closes Q-N3).** Back does the first of these that applies:
1. close the top-most layer (menu, dialog, popup, selection mode, search focus, full player);
2. on a detail route, pop it to its parent (a detail route is S3, S4, S6 as a pushed page, a Settings group page);
3. on a top-level destination other than Library, go to **Library**;
4. on Library: **exit on Android**; do nothing on desktop and iOS.

| Input | Behaviour |
|---|---|
| `Esc` (desktop) | Closes the top-most *transient* layer only (step 1). **Never** switches destination, and does nothing at a top-level page. |
| `Alt+←` / mouse back button (desktop) | The back rule, steps 2 to 4. On a detail route it pops the detail; it is not a browser-style history. |
| System back, predictive back (Android, Compact) | The back rule, steps 1 to 4. |
| Back button inside a detail page | Always labelled with the parent's name from one ARB template: "Back to {parent}" (`Library`, `Playlists`, `Albums`, …). Replaces the three different labels of audit I-N4. |

Breadcrumbs are not used. Tab (Albums/Artists/Tracks) and scroll position are restored when going back.

### 2.4 The now-playing layer (Q-N5, UX-D5 to UX-D8)

```
              Compact                              Medium / Expanded / Large
   +--------------------------+          +----+------------------------------+----------+
   | page content             |          |rail| page content                 | pane     |
   |                          |          |    |                              | Up next  |
   +--------------------------+          |    |                              | Lyrics   |
   | mini player  (64 dp)     |          +----+------------------------------+----------+
   +--------------------------+          | player bar  (88 dp, whole width)             |
   | NavigationBar            |          +----------------------------------------------+
   +--------------------------+
```

1. **Player bar (desktop and Medium+)** shows, left to right: cover and title/artist (click opens the full player),
   like, transport (shuffle, previous, play/pause, next, repeat), seek with elapsed and remaining time, the **output
   chip**, volume, add to playlist, Queue (`Q`), Lyrics (`L`), the overflow menu (mini player, full player). Layout in
   §4.1. Principle 1: it is visible on every screen except the full player.
2. **Output chip (UX-D6).** An `ActionChip` on the bar. Its text comes from `Snapshot.audio` (`output_label`, `is_direct`,
   `bit_perfect_kind`) and `Event::Audio::StreamInfoUpdated`:
   | `bit_perfect_kind` | Chip text (ARB with `{rate}`, `{bits}`) | Style |
   |---|---|---|
   | `Perfect` | "Bit-perfect · {bits}/{rate}" (for example "Bit-perfect · 24/96") | tonal, primary container |
   | `Direct` (a lossy source decoded straight to the card: direct, **not** bit-perfect) | "Direct · {bits}/{rate}" | tonal, secondary container |
   | `NotPerfect` | "Not bit-perfect" with the generic tooltip "Azurose changes the signal before it reaches the device." (the engine reports no reason: **GAP-E8**) | tonal, tertiary container |
   | `Inactive` / `Unknown` | "Shared output" | outlined |
   | no track loaded | chip hidden | |
   Clicking it opens the **Audio panel** (O4: a `Dialog` on Medium and up, a modal bottom sheet on Compact; it holds text fields and switches, so it is not a menu): output
   list (shared output and each direct device, "Bit-perfect" tag on direct ones), Equalizer `Switch` with the active
   profile and an "Open equalizer" link, ReplayGain `SegmentedButton` (Off / Track / Album), the crossfade control
   (§6.2: `SegmentedButton` Off · 2 · 4 · 6 · 8 · 10 · 12 s, a `DropdownMenu` on Compact; **disabled with "Not available
   with direct output" while direct output is active**), and a footer link "All audio settings" that opens Settings →
   Audio output. **Each control writes the same setting as its
   twin in Settings** (one state, two entry points; UX-D6 answers Q-Q5).
3. **Supporting pane "Up next | Lyrics" (Expanded and Large).** A `TabBar` with the two tabs. `Q` toggles the pane on
   *Up next*, `L` on *Lyrics*; pressing the key for the tab that is already showing closes the pane. The pane remembers
   its tab and open/closed state (UI state).
4. **Full player.** On wide windows it is a **content-area layer**: it covers the page content but **not the rail and
   not the title bar**, and it replaces the bottom player bar (it carries its own transport). Clicking a rail item
   closes it and navigates; `F` or `Esc` closes it (UX-D7; answers audit I-N5: navigation never disappears). On Compact
   it is a full-screen route opened by tapping or swiping up the mini player; swiping down or predictive back closes
   it. Its content is in §4.7.
5. **Mini player on Compact.** A 64 dp surface: cover, title and artist, like (hidden below 360 dp width), play/pause,
   next. A thin `LinearProgressIndicator` along the top edge shows progress; swipe left/right skips; tap or swipe up
   expands. When the output is `Perfect` the artist line appends " · Bit-perfect"; when it is `Direct` it appends " · Direct"
   (never "Bit-perfect" for a lossy direct stream; UX-D6: both bar and mini bar show the state, answering Q-Q4 and
   audit A-Q3).
6. **Mini-player window (desktop, `Ctrl+M`).** Separate small window, compact components only: cover, title/artist,
   previous / play / next, seek, like, and an "Open Azurose" `IconButton` that raises the main window. No queue and no
   lyrics (iced parity, UX-D8); it remembers its position (`MiniX`, `MiniY`, UI state).

### 2.5 Search as destination and field (Q-N2, UX-D9)

- **Wide windows.** The title bar holds a `SearchBar` (hint "Search your library", shortcut shown in its tooltip).
  Focusing it (click, `Ctrl+F` or `/`) navigates to the Search destination **and highlights rail item 3**; the field
  stays in the title bar and the results fill the content area. Clearing the field and pressing `Esc` returns focus to
  the page and stays on Search (no silent jump back; fixes audit I-N2).
- **Compact.** Destination 3 owns the `SearchBar` at the top of its page, focused when the tab is selected, with the
  keyboard open (fixes A-F1). A desktop window narrowed to Compact keeps its title bar (drag region and window buttons
  only), so it never loses its window controls.
- **Medium on touch** behaves like Compact; Medium on desktop behaves like wide windows.

### 2.6 YouTube Music destination (D-30, overrides O-17; plan WP10.2)

Updated by **owner decision D-30 (2026-12-18)**, overriding the earlier O-17 source-filter placement:

- **Dedicated destination (`/ytm`) when `YtmEnabled` is true and the `ytm` feature is compiled in:**
  - **Desktop (Medium/Expanded/Large):** appears as a navigation item (**YT Music**) in the WP5.19 compact left rail alongside Library, Playlists, Stats and Settings.
  - **Mobile / Compact (< 600 dp):** follows legacy Compose 1.0.1 (`Navigation.kt`): the 5-item `NavigationBar` stays at 5 destinations (`Library · Playlists · Search · YT Music · Settings`), with **YT Music** taking the 4th slot in place of Stats while YTM is enabled; **Stats** remains reachable from the Library header action button.
- **Screen layout:** follows `legacy/android` `YtmScreen` / `YtmDetailScreens` (search bar at top, `SegmentedButton` for Home / Explore / Library, horizontal/vertical shelves, album/playlist/artist detail views, sign-in & expired-auth banners), adapted responsively on wide desktop screens (multi-column grids, keyboard & mouse navigation) using official `material_ui` M3 Expressive components (§3.6).
- **Settings → Online sources** carries the YTM settings panel (enable toggle, account status, sign-in via Android WebView or cookie import on Linux & Android, audio quality, music video toggle).
- **Data boundary:** YTM items play in the queue and record listening history only; they never enter the local library, collections, or backups.

### 2.6b Legacy UI Alignment & Desktop Mini-Player (D-30)

- **Desktop (WP5.19 + WP5.20):** keeps WP5.19's fixed compact left rail, `AzuroseLogo` title bar, balanced 3-column player bar, and 1-block fullscreen player, plus `UX_SPEC` UX improvements (settings search, two-section queue, global search, multi-select, drag-drop) and §3.6 official M3 Expressive rules (no blur). Sub-screens (Library, Album/Artist detail, Playlists, Stats/Recap, Settings, Player) are aligned closer to `legacy/desktop-iced` 1.0.0 density and hierarchy, and the separate desktop **Mini-player window** (`Ctrl+M` / S12) is restored.
- **Mobile / Compact (WP6.5):** aligns `MiniBar`, `NowPlaying` (tonal backdrop, Queue / Lyrics / Audio+VolumeEq / Video controls), and Library/Detail/Playlists/Search/Stats/Settings compact layouts to `legacy/android` Compose 1.0.1 while reusing the shared `app/lib/features/` slices via `presentation/layouts/`.

### 2.7 Capability-driven visibility

Destinations never change with capabilities. **Controls and groups** are hidden through `BackendCaps` and OS queries
(plan §3.8 `core/platform`): a row that does not apply to the platform is not rendered and does not appear in settings
search. Examples are called out in §6. A feature that is *disabled by a setting* but present (Stats with listening
history off) stays visible and explains itself (§8).

---

## 3. Screen inventory

Routes are planned (the planned `app/router.dart` of plan §3.8, not yet created). "Wide" = Expanded and Large. WP = the P5 work package that builds it
(plan §4/P5); Android and iOS use the same screens in P6/P9.

### 3.1 Screens

| Id | Screen | Route (planned) | Size-class behaviour | iced 1.0.0 / Compose 1.0.1 origin | WP |
|---|---|---|---|---|---|
| S1 | **Shell**: title bar, rail or bar, player bar or mini player, supporting-pane host, scan banner host | (wraps all) | §2.2 | iced top bar + player bar (`iced-01`); Compose `AzuroseShell` | 5.1 |
| S2 | **Library** with tabs S2a Albums, S2b Artists, S2c Tracks | `/library`, `/library/{albums,artists,tracks}` | Wide: toolbar + grid/list; S2b is list-detail when the content area is ≥ 720 dp (§2.2: with the pane open, from a 1160 dp window). Compact: single pane | `iced-01`, `iced-05`, `iced-06`; Compose Library (no Tracks view) | 5.2 |
| S3 | **Album detail** | `/library/albums/:key` (percent-encoded key, §2.3) | Pushed page on every class | `iced-07`; Compose album screen | 5.2 |
| S4 | **Artist detail** | `/library/artists/:key` (percent-encoded key) | Detail pane of S2b on wide, pushed page otherwise | iced artist page; Compose artist screen | 5.2 |
| S5 | **Playlists** (master list) | `/playlists` | List-detail with S6 when content ≥ 720 dp; otherwise a list that pushes S6 | `iced-09`; Compose Playlists | 5.2 |
| S6 | **Playlist detail** (Favorites, custom, smart) | `/playlists/:id` | Detail pane of S5 on wide, pushed page otherwise | iced playlist page, `iced-26` (reorder) | 5.2 |
| S7 | **Smart playlist editor** | dialog over S5/S6 | `Dialog` on wide, `Dialog.fullscreen` on Compact | `iced-10`; Compose smart editor | 5.6 |
| S8 | **Search** | `/search` | One layout; dense rows; field in title bar (wide desktop) or on the page | `iced-11`; Compose Search | 5.12 |
| S9 | **Up next** (queue) | pane tab (wide) · full-player tab (Compact, Medium) | §4.6 | `iced-12`, `iced-14`; Compose `QueuePanel` | 5.4 |
| S10 | **Lyrics** | pane tab (wide) · full-player tab (Compact, Medium) | synced lyrics view, click-to-seek | `iced-15`; Compose lyrics tab | 5.3 |
| S11 | **Full player** | layer (wide) · route `/player` (Compact, Medium) | §4.7 | iced full player (`iced-14`); Compose `NowPlayingScreen` | 5.3 |
| S12 | **Mini player**: bar on Compact; separate window on desktop | `/mini` window | §2.4 | `iced-27`; Compose `MiniBar` | 5.1 |
| S13 | **Settings** (index + 11 group pages, incl. **Equalizer**) | `/settings`, `/settings/:group` | List-detail on wide, index → page on Compact | `iced-16`–`iced-19`; Compose Settings | 5.5 |
| S14 | **Stats** (Overview · Tracks · Artists · Albums · History) | `/stats` | One layout; KPI grid reflows | `iced-21`; Compose Stats | 5.7 |
| S15 | **Recap** (due card on S14, story route) | `/stats/recap/:period` | Story is `Dialog.fullscreen` on every class | `iced-22` | 5.7 |
| S16 | **Onboarding** (first run) | `/welcome` (only while no library source exists) | Centered card (wide), full screen (Compact) | none in iced; Compose permission prompt | 5.13 |

### 3.2 Overlays and dialogs

Every overlay is an official component (`MenuAnchor`, `AlertDialog`, `Dialog`, `Dialog.fullscreen`,
`showModalBottomSheet`, `SnackBar`). "Compact" is where the container changes.

| Id | Overlay | Container (wide → Compact) | Opened from | WP |
|---|---|---|---|---|
| O1 | Context menu of every item type | `MenuAnchor` (right-click, `Menu`, `Shift+F10`) → long-press / ⋮ opens a modal bottom sheet | rows, cards, queue rows | 5.0/5.6 |
| O2 | Selection bar (multi-select) | replaces the toolbar → contextual app bar | S2, S3, S6, S9 | 5.2 |
| O3 | Add-to-playlist picker | `Dialog` (Medium and up) with search + "New playlist" → modal bottom sheet (Compact). Not a `MenuAnchor`: it holds a `TextField` and `CheckboxListTile`s | row "+" button, bar, `Ctrl+P` | 5.6 |
| O4 | Audio panel | `Dialog` (Medium and up) from the output chip → modal bottom sheet (Compact). Not a `MenuAnchor`: it holds `Switch`, `SegmentedButton` and a `DropdownMenu` | S1 chip, S11 | 5.1 |
| O5 | Album / track tag editor (with cover picker and lyric picker layers) | `Dialog` → `Dialog.fullscreen` | S3, track menu, selection bar | 5.6 |
| O6 | Lyrics batch fetch | `Dialog` → `Dialog.fullscreen` | Settings → Online sources | 5.6 |
| O7 | Create / rename playlist | `AlertDialog` with one field | S5, O3 | 5.6 |
| O8 | Confirm dialogs (§8.3 lists every one) | `AlertDialog` | see §7 | 5.6 |
| O9 | Import / export dialogs: playlist file, backup, listening history, Spotify / YouTube Music link, missing files | `Dialog` → `Dialog.fullscreen` | Settings → Backup and restore, History and recaps; S5, S14 overflow | 5.6 |
| O10 | Keyboard shortcuts sheet (the **only** shortcut list) | `Dialog` (searchable) | `?`, Settings → About | 5.6/5.9 |
| O11 | Close-to-tray choice (first close) | `AlertDialog` with "Remember my choice" `Checkbox` | window close, desktop | 5.8 |
| O12 | Snackbar host (Undo, confirmations, errors) | `SnackBar` (above the player bar or mini player) | everywhere | 5.1 |
| O13 | Scan banner | `MaterialBanner` inside the shell (not a modal) | scan start | 5.13 |

---

## 4. Layouts: Expanded and Compact wireframes

Frames are drawn at about 100 columns for Expanded (1200×800) and 40 columns for Compact (390×844). A frame shows
structure and component names, not pixel sizes. Where a block repeats, it is drawn once. All text is an ARB string.

### 4.1 S1 Shell

**Expanded / Large (reference)**

```
+--------------------------------------------------------------------------------------------------+
| Azurose   ( Search your library ........................ Ctrl+F )   [ Add music v ]   ( _ )( o )( x ) |  title bar 48 dp
+--------+---------------------------------------------------------------------+------------------+
| ( ☰ )  |  <- menu button, Large only: collapses the extended rail            | [Up next][Lyrics]|
| ( lib )|                                                                     |                  |
| Library| page content (S2…S8, S13, S14)                                      |                  |
| (list) |                                                                     |  supporting pane |
|Playlist|                                                                     |  360 dp, toggled |
| (srch) |                                                                     |  by Q / L        |
| Search |                                                                     |                  |
| (stat) |                                                                     |                  |
| Stats  |                                                                     |                  |
|        |                                                                     |                  |
| (gear) |                                                                     |                  |
|Settings|                                                                     |                  |
+--------+---------------------------------------------------------------------+------------------+
| (cover) Title - Artist (heart)  (shuf)(prev)(PLAY)(next)(rep)  0:42 ░░░░░░░░░░░░ -3:10                |
|                           < Bit-perfect · 24/96 >  (vol) ░░░░  (+pl) (Q) (L) ( ⋮ )                 |  player bar 88 dp
+--------------------------------------------------------------------------------------------------+
```

- The rail's `( ☰ )` menu button exists only on Large (extended rail); it toggles extended / collapsed (UX-D2).
- The title bar is the borderless desktop title bar (plan §3.6): a `surface` region, draggable, with the `SearchBar`,
  the **Add music** `FilledButton.tonal` + `MenuAnchor` ("Add folders…", "Add files…", "Rescan library `F5`") and the
  window `IconButton`s (hidden when `ShowTitlebar` is off; the area stays draggable).
- **Desktop windows keep a title bar in every size class** (the window is borderless, so it carries the drag region and the
  window buttons). At Compact width it holds only the app name, the drag region and the window buttons: search is
  destination 3 and Add music is in the Library overflow menu. On touch devices (Android, iOS) there is no title bar;
  Add music lives in the Library overflow menu and the empty states (§4.2).
- **Scan banner (O13)** sits between the title bar and the page when a scan runs (§8.4).
- **Player bar collapse rules** (priority order, last item drops first): Large shows everything. Expanded below 1100 dp
  drops the volume `Slider` (the mute `IconButton` stays and opens a volume popup) and moves "mini player" and "full
  player" into the ⋮ menu. Medium shows cover, title, previous/play/next, seek, chip, Queue and ⋮ (shuffle, repeat,
  like, volume, add to playlist, lyrics move into ⋮).

**Compact** (a desktop window at this width adds the title bar row above the page: app name, drag region, window buttons)

```
+--------------------------------------+
| page content (AppBar + body)         |
|                                      |
+--------------------------------------+
| (cover) Title                  (p)(n)|  mini player 64 dp, progress line on top
|         Artist · Bit-perfect         |
+--------------------------------------+
| (lib)  (list)  (srch)  (stat) (gear) |  NavigationBar
| Library Playlists Search Stats Settings|
+--------------------------------------+
```

The mini player hides when nothing is loaded (principle 1 still holds: nothing is playing).

### 4.2 S2 Library

**Albums, Expanded.** Frames today: `iced-01`, `iced-02`, `iced-28`.

```
+--------+----------------------------------------------------------------------------------------+
| rail   |  Library                                                                               |
|        |  [ Albums ] [ Artists ] [ Tracks ]                  ( Local | YouTube Music )  <hidden>|
|        |  [ Filter albums.................. ]  < Favorites >< Hi-res >< Lossless >< DSD >< Recently added >
|        |  Sort [ Date added  v ] (down)   View ( grid | list )              [ Play ] [ Shuffle ]  |
|        |                                                                                        |
|        |  +--------+  +--------+  +--------+  +--------+  +--------+  +--------+                 |
|        |  | [ ]    |  |        |  |        |  |        |  |        |  |        |   [ ] = select  |
|        |  | cover  |  | cover  |  | cover  |  | cover  |  | cover  |  | cover  |   checkbox on   |
|        |  |    (▶) |  |        |  |        |  |        |  |        |  |        |   hover; (▶)    |
|        |  +--------+  +--------+  +--------+  +--------+  +--------+  +--------+   plays it      |
|        |  Album title                                                                            |
|        |  Artist · 2024                                                                          |
|        |  FLAC / 24BIT / 96KHZ                                                                   |
+--------+----------------------------------------------------------------------------------------+
```

- **Tabs** are a `TabBar` (in-page tabs). The selected tab is UI state (`LibraryView`).
- **Filter field** is a dense outlined `TextField` (leading `filter_list`, clear button). Filtering is as-you-type; the
  chips combine with AND; a chip row that does not fit scrolls horizontally (UX-D10). **GAP-Q1** (no engine query
  takes a text or chip filter today).
- **Sort** is a `DropdownMenu` of the field plus a direction `IconButton`, mapped to the 12 `LibrarySort` variants
  (Date added, Name, Artist, Year, Last played, Play count; each ascending/descending). The view mode is a two-segment
  `SegmentedButton`. Sort and view are UI state (`LibrarySort`, per-tab view in UI state).
- **Play / Shuffle** act on **what the toolbar currently shows** (filtered, sorted) and say so: the tooltip is "Play the
  {count} tracks shown". Disabled with the reason in the tooltip when the result is empty (fixes audit I-L3).
  Bridge builds the track list in Rust (**GAP-B1**).
- **Card.** `Card` (filled) with cover, title (one line), "Artist · Year", quality line (the engine's
  `AlbumSummary.quality` string, shown verbatim as a data label). Hover shows a **(▶) play button** on the cover and a
  selection checkbox. Click opens S3. Right-click opens O1. Cover-less albums show the letter tile of the album name.
- **List view** (alternative to the grid): the track-row pattern of S2c with the album as a row (cover 48, title, artist,
  year, quality, track count, duration).
- **Multi-select (UX-D11).** Hover checkbox, `Ctrl+click` toggles, `Shift+click` selects a range, `Ctrl+A` selects all
  shown. As soon as one item is selected the toolbar rows are replaced by the **selection bar**:

```
|  [x] 3 selected    [ Play ] [ Play next ] [ Add to queue ] [ Add to playlist v ] ( heart ) ( ⋮ )   ( x ) |
```

  `⋮` holds Edit tags and Remove from library (albums only). A selection has no "Go to…" (it has no single target).
  `Esc` or (x) clears the selection.

**Artists, Expanded** (list-detail when the content area is ≥ 720 dp; pushed page below)

```
|        |  [ Albums ] [ Artists ] [ Tracks ]                                                       |
|        |  [ Filter artists...... ]   Sort [ Name v ] (up)                                         |
|        |  +---------------------------+  +-----------------------------------------------------+ |
|        |  | (avatar) Aster        2 alb|  | (image)  Aster                                      | |
|        |  | (avatar) Cinder       3 alb|  |          2 albums · 14 tracks                       | |
|        |  | (avatar) Salt         1 alb|  |  [ Play ] [ Shuffle ]  ( ⋮ )                        | |
|        |  |  …                        |  |  Most played                                         | |
|        |  +---------------------------+  |   1  Track name ................ 3:41   ( + )( ⋮ )   | |
|        |   320 dp master list            |  Albums                                              | |
|        |                                 |   +------+ +------+ +------+                         | |
|        |                                 +-----------------------------------------------------+ |
```

- The master rows are the engine's `ArtistSummary` grouping (**Q-D3 decided, §13**: `A & B` keeps splitting into two
  artists, today's behaviour).
- An empty Artists tab has the same call to action as Albums (fixes audit I-E2).

**Tracks, Expanded.** Frame today: `iced-05`.

```
|        |  [ Albums ] [ Artists ] [ Tracks ]                                                       |
|        |  [ Filter tracks.......... ] < Favorites >< Hi-res >< Lossless >< DSD >< Recently added >    |
|        |  Sort [ Name v ] (up)                                               [ Play ] [ Shuffle ] |
|        |  +----+ Title / Artist ............ Album ............ Quality ........ Time ..........+ |
|        |  |cvr | Track name                 Album name         FLAC 24/96      3:41  (♡)(+)(⋮) |
|        |  |cvr | Another track              Other album        MP3             4:02  (♡)(+)(⋮) |
|        |  …                                                                                      |
```

- Columns (Q-F4, UX-D12): cover 40 dp, **Title** with the artist as the second line, **Album**, **Quality**
  (formatted by the UI from `TrackSummary.codec`, `bits_per_sample` and `sample_rate`: "FLAC 24/96", "FLAC 16/44.1"; a
  lossy file shows its codec only, "MP3", because `TrackSummary` has no bitrate; a zero bit depth or rate is omitted),
  **Duration**. The `(♡)(+)(⋮)` actions (like, add to playlist, menu) appear on hover and on focus, always visible on the playing row. Album, Quality and Duration
  columns drop on narrower windows in that order.
- **Sortable by** the sort menu, not by column headers: Name (title), Artist, Date added, Year, Last played, Play
  count. Album and Quality are display-only (the `LibrarySort` enum has no such variants; adding them is not needed
  for parity).
- A **row** plays on double-click or `Enter` (the list from that row, in the current sort and filter); single click
  selects. The playing row is marked with an equalizer glyph and the `primary` role.
- The `#` column of iced (album track number) is dropped from this list; it stays in S3.

**Compact**

```
+--------------------------------------+      +--------------------------------------+
| Library                  (find)  ( ⋮ )|      | Library                  (find)  ( ⋮ )|
| [ Albums ][ Artists ][ Tracks ]      |      | [x] 2 selected   (play)(+pl)( ⋮ )  (x)|  selection mode
| < Favorites >< Hi-res >< Lossless > …→   |      | +----------+ +----------+            |
| Sort [Date added v](down)  (grid|list)|      | | [x]cover | | [x]cover |            |
| +----------+ +----------+            |      | +----------+ +----------+            |
| |  cover   | |  cover   |            |      | Title        Title                   |
| +----------+ +----------+            |      +--------------------------------------+
| Title        Title                   |
| Artist·2024  Artist·2023             |      (find) toggles the Filter row open; (⋮) = Add music,
| ...                                  |      Rescan library, Sort and view if the row is closed.
+--------------------------------------+
```

- Two-column grid (three at ≥ 480 dp); the list view is a row list.
- **Long-press** a card or row enters selection mode (UX-D11): the app bar becomes the selection bar (Play, Add to
  playlist, ⋮ with Play next, Add to queue, Add to favorites, Edit tags, Remove from library). Back or (x) leaves it.
- Albums and tracks have no hover play on touch: opening the album and tapping Play is 2 taps (§5, T1).

### 4.3 S3 Album detail and S4 Artist detail

**Album detail, Expanded.** Frames today: `iced-07`, `iced-26`.

```
|        |  ( ← Back to Albums )                                                                   |
|        |  +--------+   Album title                                                               |
|        |  | cover  |   Artist (link) · 2024 · 12 tracks · 48 min          < FLAC / 24BIT / 96KHZ >|
|        |  | 200 dp |   [ Play ] [ Shuffle ] ( heart ) ( ⋮ )                       |
|        |  +--------+                                                                             |
|        |  Disc 1                                                                                 |
|        |   1   Track one ........................................ 3:41            (♡)(+)(⋮)      |
|        |   2   Track two ........................................ 4:02                          |
|        |  Disc 2 …                                                                               |
```

- Actions: `FilledButton` Play, `FilledButton.tonal` Shuffle, add-all-to-favorites `IconButton` (selectable), ⋮ = the Album
  catalogue (§7.1) with **Remove from library** in its own section at the bottom, below a divider and in the error
  colour role (UX-D13, answers Q-X4 and audit I-L2).
- Rows show the track number, title, optional artist (when it differs from the album artist), duration; quality when
  the album mixes formats. Multi-disc albums show "Disc N" section headers.
- **Reorder:** albums whose tracks have no numbers show a drag handle (`ReorderableListView`) and keep the iced
  hand-order behaviour (`Collections::SetAlbumOrder`); a handle is visible on hover only for those albums.
- Multi-select works as in S2c.

**Compact:** cover (160 dp, centered) with title, artist, year and quality chip below; Play and Shuffle side by side;
heart and ⋮ in the app bar; the same rows without the hover buttons (the ⋮ per row stays).

**Artist detail** (detail pane of S2b, shown above): header (picture or letter tile, name, counts), Play, Shuffle, ⋮
(Play next, Add to queue, Change picture, Reset picture; picture actions need **GAP-B3**), a "Most played" list (top 5,
"Show all" expands) and the albums grid. On Compact it is a pushed page with the same blocks stacked.

### 4.4 S5 Playlists, S6 Playlist detail, S7 Smart playlist editor

**Expanded** (list-detail). Frames today: `iced-09`, `iced-10`, `iced-26`.

```
|        |  Playlists                                       [ New playlist ] ( ⋮ )                  |
|        |  +---------------------------+  +----------------------------------------------------+  |
|        |  | (heart) Favorites     11  |  | (cover)  Road trip                                 |  |
|        |  | Playlists                 |  |          12 tracks · 48 min                        |  |
|        |  | (cvr) Road trip       12  |  |  [ Play ] [ Shuffle ] ( ⋮ )                        |  |
|        |  | (cvr) Focus            0  |  |   (=) 1  Track …………………… 3:41            ( x )( ⋮ ) |  |
|        |  | Smart playlists           |  |   (=) 2  Track …………………… 4:02            ( x )( ⋮ ) |  |
|        |  | (cvr) Recently added      |  |   drag handle (=); ( x ) removes with Undo           |  |
|        |  | (cvr) Most played         |  +----------------------------------------------------+  |
|        |  +---------------------------+                                                          |
```

- The master list has three labelled sections: **Favorites** (one row), **Playlists** (custom, with a "+" row), **Smart
  playlists** (with a "+" row). The two kinds are separated by headings, not by a small count (fixes audit I-P2).
- `⋮` in the header: "New smart playlist…", "Import playlist or backup…" (one entry for M3U/M3U8 and ZIP, UX-D14; the
  dialog follows the file's kind, §6.2 group 9), "Import from Spotify or YouTube Music link…", "Backup and restore…" (opens Settings → Backup and restore). The backup card of the
  old page is gone.
- **Detail pane:** a custom playlist supports drag reorder with a visible handle (`SetPlaylistOrder`), per-row remove
  (Undo snackbar, UX-D15), and rename (`F2`, inline title edit). Favorites reorders with `SetLikedOrder`. A smart
  playlist shows its rules as read-only chips, a "Edit rules" `FilledButton.tonal`, and its computed order; it has no
  handle and no remove.
- **Drop target:** every row of the master list accepts dragged tracks and albums (§5.4, WP5.14).
- **Smart editor (S7)**, frame today `iced-10`:

```
+-------------------------------------------------------------+
|  New smart playlist                                          |
|  Name [ ...................................... ]              |
|  Match ( All | Any ) of these rules                           |
|  [ Artist v ] [ contains v ] [ ............ ]            ( x ) |
|  [ Year v   ] [ after v    ] [ 2020 ........ ]            ( x ) |
|  [ + Add rule ]                                              |
|  Order [ Date added v ]   Limit [ 50 ]                        |
|  38 tracks match                                             |
|                                      [ Cancel ]  [ Save ]     |
+-------------------------------------------------------------+
```

  **Save stays enabled.** Pressing it with an empty name does not save: it shows the helper "Enter a name" under the
  field and moves focus there (audit: the old disabled Create gave no reason). `Dialog.fullscreen` on Compact.

**Compact:** the master list is the page; tapping a playlist pushes S6. "New playlist" is a `FloatingActionButton`
(plan §3.6); smart playlists are created from the ⋮ menu. Rows have a ⋮ menu (the playlist catalogue, §7.1).

```
+--------------------------------------+      +--------------------------------------+
| Playlists                       ( ⋮ )|      | ( ← ) Road trip              ( ⋮ )   |  S6 pushed page
| (heart) Favorites               11 ⋮ |      | +------+  12 tracks · 48 min          |
| Playlists                            |      | |cover |  [ Play ]  [ Shuffle ]        |
| (cvr) Road trip                 12 ⋮ |      | +------+                              |
| (cvr) Focus                      0 ⋮ |      | (=) 1  Track name        3:41      ⋮ |
| Smart playlists                      |      | (=) 2  Track name        4:02      ⋮ |
| (cvr) Recently added               ⋮ |      |  swipe a row to remove (Undo);        |
| (cvr) Most played                  ⋮ |      |  drag the handle (=) to reorder       |
|                              ( + )   |      |                                      |
+--------------------------------------+      +--------------------------------------+
   S5 (FAB = New playlist)                       S6; a smart playlist shows its rules as chips and
                                                 "Edit rules" instead of handles and remove
```

### 4.5 S8 Search

**Expanded.** Frame today: `iced-11`.

```
| title bar:  ( Search your library:  ast ................... x )                                  |
+--------+------------------------------------------------------------------------------------------+
| rail   |  < All >< Tracks >< Albums >< Artists >< Playlists >< YouTube Music (hidden) >             |
|(Search |  Tracks  (7)                                                                [ Show all 7 ]|
| active)|   ▶ Track name ........ Artist ........ Album ........ FLAC 24/96 ...... 3:41 (♡)(+)(⋮)  | ← first row = top hit
|        |   …                                                                                      |
|        |  Albums  (2)                                                                             |
|        |   (cvr) Album title — Artist · 2024 · 12 tracks                                          |
|        |  Artists (1)   (img) Aster — 2 albums                                                    |
|        |  Playlists (0)                                                                           |
|        |  {play} the top hit · {queue} adds it to the queue · {down} moves into the results       |
+--------+------------------------------------------------------------------------------------------+
```

- **Dense rows** with group headings, not cover cards (UX-D16, answers Q-F2). Group order: Tracks, Albums, Artists,
  Playlists (§3.7). Each group shows its first **8 tracks / 6 albums / 5 artists / 5 playlists**; "Show all N" expands
  in place up to the engine caps (**200 / 60 / 60**; `SearchResults.truncated` adds "Showing the first {count}. Refine
  your search."). The type chips filter to one group (a `ChoiceChip` row; "All" is the default).
- **Matching** (UX-D17): case- and diacritic-insensitive, every word of the query must match (AND), over track title,
  artist and album; album name and album artist; artist name; playlist name. Genre, year, format and lyrics are not
  searched. Today's engine does substring-on-lowercase only (`fold` = `to_lowercase`), so diacritic folding and word
  matching are **GAP-C1**. Latency target: under 50 ms from Rust for a 25 000-track library (plan principle 8,
  measured in WP5.12).
- **Idle state** (empty field): "Recent searches" (up to 10, each with a remove (x), plus "Clear recent searches");
  recent searches are UI state (**GAP-U1**).
- The hint row under the results is one ARB message with a placeholder per key; each shortcut is formatted from the
  shortcut definition (§10.2 rule 4), never typed into the string.
- **Keyboard** is §9.3. The first row of the first non-empty group is the **top hit** and is highlighted while the
  focus is in the field; `Enter` activates it.

**Compact**

```
+--------------------------------------+
| ( Search tracks, albums, artists  x )|  SearchBar, focused on arrival
| < All >< Tracks >< Albums >< Artists >  → scrolls
| Tracks (7)                 Show all 7|
|  (cvr) Track name              (⋮)   |
|        Artist · Album                 |
| Albums (2)                           |
|  …                                   |
+--------------------------------------+
```

Tapping a track plays the result list from it (iced and Compose behaviour); the ⋮ opens the track bottom sheet.

### 4.6 S9 Up next and S10 Lyrics (supporting pane and full-player tabs)

**Expanded / Large: the supporting pane** (360 dp). Frames today: `iced-12`, `iced-14`, `iced-15`.

```
+--------------------------------------+     +--------------------------------------+
| [ Up next ] [ Lyrics ]       ( ⋮ ) (x)|     | [ Up next ] [ Lyrics ]       ( ⋮ ) (x)|
| Now playing                          |     |  ♪ previous line (dim)               |
| (cvr) Track name            2:14/3:41|     |  ♪ CURRENT LINE (primary, larger)    |
|       Artist                          |     |  ♪ next line                         |
| Play next · 2             [ Clear ]  |     |  ♪ …           (click a line = seek)  |
|  (=) (cvr) Track one          ( x )  |     |  Source: Sidecar LRC · Synced        |
|  (=) (cvr) Track two          ( x )  |     |  [ Search online ]  [ Reload ]        |
| Next from Album title · 4 of 12      |     +--------------------------------------+
|  (=)  5 Track …               ( x )  |
|  (=)  6 Track …               ( x )  |
| 14 tracks · 52 min   [ Save as playlist ] |
+--------------------------------------+
```

- **Queue model (O-15, UX-D18).** Three blocks: **Now playing** (the current track), **Play next** (user section; only
  shown when it holds items; heading with the count and a "Clear" `TextButton`), **Next from {source}** (the source
  context: `SourceSummary.descriptor.title` and the cursor "4 of 12"). The user section drains before the source;
  switching source never discards it (engine behaviour, `docs/Architect.md` §2).
- **Add to queue** appends to the **end of the Play next section** (verified: `InsertIntoQueue` →
  `insert_into_queue`, "append at the end of the user section"); **Play next** inserts at its front
  (`InsertPlayNext`). This confirms the §3.7 default and answers **Q-Q1**.
- **Rows** (`ReorderableListView`, virtualised from `queue_page(section, offset, limit ≤ 500)`): drag handle `(=)`,
  cover 40 dp, title, artist, duration; the remove `(x)` shows on hover and focus. Click jumps to the row
  (`JumpToQueue`). **Rows can be dragged across sections** (GAP-E2, closed by WP5.16a): a source row dropped into
  Play next becomes a user item; a user row dropped into the source joins it at the drop position. Dragging the
  playing source row into Play next keeps it playing and re-anchors the Play next section where it was.
- **Keyboard reorder** (Q-Q6): `Alt+↑` / `Alt+↓` moves the focused row one place (`MoveInQueue`); `Delete` removes it.
- **Menu ⋮** (pane header): "Save queue as playlist…", "Clear play next", "Clear queue", "Go to current track".
- **Clear** (UX-D19, answers Q-Q2): *Clear play next* sends `ClearQueue(PlayNext)`. *Clear queue* means "clear
  everything that has not played yet **and keep the current track playing**". The engine cannot express that today:
  `ClearQueue(Upcoming)` (GAP-E3, closed by WP5.16a) does exactly that; "Clear queue" sends it. "Clear play next" is
  hidden when the current track is in Play next. The T4c target is measured in WP5.4 (§5.1).
- **Undo** (UX-D15): remove, clear and reorder each show an Undo snackbar (§10.4), driven by the engine's single-slot
  journal (GAP-E4, closed by WP5.16a): `UndoAvailable{kind, token, expires_at_ms}`, `Command::Undo{token}`, 8 s. The
  slot is valid only while the current queue entry (row) is unchanged; any move to another row (Next, natural end,
  jump, new source) or a later edit withdraws it with `UndoExpired`, and the snackbar's Undo disappears.
- **Save as playlist** (UX-D20): a dialog with one name field (default "Queue · {date}") creates the playlist with
  `CreatePlaylistWithTracks { name, track_ids }`, the ids read from `queue_page` for both sections (current track
  first). It saves the whole queue, played items excluded.
- **Lyrics tab:** the synced lyrics view (custom widget allowed by §3.6): the current line uses the `primary` role and a
  larger `TextTheme` style, scrolling follows playback with a spring; clicking a line seeks. Unsynced lyrics show as
  plain scrolling text. Header line: source and sync state. Buttons: "Search online" (single-track fetch: **GAP-B2**)
  and "Reload" (`Lyrics::ReloadCurrent`). The pane never takes keyboard focus away from the page when it opens.

**Compact / Medium: tabs inside the full player** (§4.7). Same blocks, same rows; the row remove is a swipe-to-dismiss
(`Dismissible`, with Undo) plus the ⋮ menu, the handle drags immediately (no long-press), and the touch target is 48 dp.

### 4.7 S11 Full player and S12 Mini player

**Expanded / Large: content-area layer.** Frame today: `iced-14` (the iced version replaces the window; this one does
not, UX-D7).

```
+--------+----------------------------------------------------------------------------------+
| rail   |  ( v Close )                    Now playing · Album title                    ( ⋮ )|
| stays  |                                                                                   |
|        |   +------------------+     Track name                                            |
|        |   |                  |     Artist (link) · Album (link)                          |
|        |   |      cover       |     < FLAC · 44.1 kHz · 16-bit · 124 kbps >  < Shared output >
|        |   |   (MaterialShape |                                                           |
|        |   |    clip allowed) |     [ Up next ] [ Lyrics ]  ← same two tabs as the pane   |
|        |   +------------------+     (tab content, as in §4.6, wider)                      |
|        |   0:42 ░░░░░░░░░░░░░░░░░░░░ -3:10                                                |
|        |   (heart)(shuf)(prev)(PLAY)(next)(rep)        (vol)░░░  (+pl)  ( Audio )         |
+--------+----------------------------------------------------------------------------------+
```

- Large cover on the left; the right column holds the same "Up next | Lyrics" tabs as the pane (one implementation).
  The player bar is hidden while this layer shows; the title bar and rail stay.
- Colour comes from the cover-seeded scheme: tonal surfaces only, no blur (§3.6, §7.3). The cover may be clipped with an
  official `MaterialShapes` shape.
- The two chips: the **spec chip** (format, rate, depth, bitrate; plain label, formatted by the UI from `StreamInfo` and the
  track's `TrackSummary`, §10.1) and the **output chip** (clickable,
  opens O4; same states as §2.4). The unlabeled speaker/sliders icons of iced (audit I-Q6) are gone: mute lives on the
  volume control and the audio panel behind the labelled "Audio" `FilledButton.tonal`.
- Below 1000 dp the cover shrinks and the tabs move under it.

**Compact: full-screen route** (opens on the last used tab, default "Playing")

```
+--------------------------------------+   +--------------------------------------+
| ( v )   Now playing    (+pl)( ⋮ )  |   | ( v )   Up next        (+pl)( ⋮ )  |
| [Playing][Up next][Lyrics][Audio]    |   | [Playing][Up next][Lyrics][Audio]    |
|                                      |   | Now playing                          |
|          +--------------+            |   | (cvr) Track name                     |
|          |    cover     |            |   | Play next · 2           [ Clear ]    |
|          +--------------+            |   |  (=) Track one              ( x )    |
| Track name                    (heart)|   |  (=) Track two              ( x )    |
| Artist                               |   | Next from Album title                |
| < Bit-perfect · 24/96 > < FLAC 24/96 >|   |  …                                   |
| 0:42 ░░░░░░░░░░░░░░░░░░░ -3:10       |   +--------------------------------------+
| (shuf)(prev)( PLAY )(next)(rep)      |   | 0:42 ░░░░░░░░░░░░░░ -3:10  (prev)(P)(n)|  now-playing strip,
|                                (vol) |   +--------------------------------------+  on Up next, Lyrics, Audio
+--------------------------------------+
```

- **Tabs** (UX-D21, a modification of the §3.7 three tabs): **Playing · Up next · Lyrics · Audio**. "Playing" is the
  cover page the Compose app had as "Cover"; keeping it a tab means the layout is one `TabBarView`. **Audio** holds
  the output list (with the USB DAC `Switch` and DSD mode on Android), the EQ `Switch` + profile and "Open equalizer",
  ReplayGain, crossfade (a `DropdownMenu`, disabled with a reason while direct output is active) and the volume `Slider`
  (where the platform has an app volume). Tapping the chip on the
  Playing tab jumps to Audio.
- A **now-playing strip** (seek line, previous, play/pause, next) stays at the bottom of the Up next, Lyrics and Audio
  tabs so transport is always one tap away (principle 1).
- The "Add to playlist" `IconButton` is in the **header of every tab** (beside ⋮), so adding the current track is **3
  taps from any tab** starting at the mini player (§5.1, T3a). The ⋮ menu holds Go to album, Go to artist and Edit tags.
- Swipe left/right on the cover changes track; swipe down or predictive back closes.

**Mini player window (desktop, `Ctrl+M`).** Frame today: `iced-27`.

```
+---------------------------------------------------------+
| (cover)  Track name                    ( heart )( open ) |   400 x 122 dp, compact components
|          Artist                                           |
|  (prev)  ( PLAY )  (next)    0:42 ░░░░░░░░░░ -3:10       |
+---------------------------------------------------------+
```

### 4.8 S13 Settings

**Expanded / Large: list-detail.** Frames today: `iced-16`–`iced-19`.

```
|        |  Settings                                                                                |
|        |  ( Search settings ......................................... )                        |
|        |  +--------------------------+  +--------------------------------------------------+     |
|        |  | Playback                 |  | Playback                                          |     |
|        |  | Audio output             |  |                                                   |     |
|        |  | Equalizer                |  |  Crossfade                                        |     |
|        |  | Library                  |  |  Fade between tracks. Skipped inside an album.     |     |
|        |  | Appearance               |  |  ( Off | 2 | 4 | 6 | 8 | 10 | 12 s )  |     |
|        |  | Online sources           |  |                                                   |     |
|        |  | Integrations             |  |  ReplayGain mode                                  |     |
|        |  | History and recaps       |  |  Match loudness between tracks.                   |     |
|        |  | Backup and restore       |  |  ( Off | Track | Album )                          |     |
|        |  | Advanced                 |  |  Scan ReplayGain automatically            [ on ]   |     |
|        |  | About                    |  |  [ Scan now ]                                     |     |
|        |  +--------------------------+  +--------------------------------------------------+     |
```

- **Search field at the top**, focused when the Settings destination opens on a wide window (so T6 is
  Settings, type, act). Results replace the detail with a flat list of matching rows (the real controls, not links),
  each prefixed by its group name (for example "Playback · Crossfade"); `Esc` clears the search. The search index is
  the ARB label, description and a keyword list per row (Dart, no engine call). Rows hidden by capabilities are not
  indexed.
- **Rows** are `ListTile` + `Switch` / `Checkbox` / `Radio` / `SegmentedButton` / `DropdownMenu` / `Slider`; each has a
  **one-line description of what it changes** in the `subtitle` (plan principle 5; the audit's hover tooltips are not
  used, I-S3). Rows whose prerequisite is off stay visible but disabled with the reason in the subtitle (for example
  "Turn on listening history first").
- **Restart-bound rows** (GPU, display backend) say "Applies after restart" in the subtitle. There is no restart
  action in 2.0.0 (UX-D22, answers Q-S9).
- The group page header carries the group name; on wide windows the group list stays on the left (selected state is a
  `ListTile(selected: true)` rows).

**Compact:** page 1 is the search field above the group list (11 `ListTile`s with a one-line summary, for example
"Crossfade, ReplayGain"); tapping a group pushes its page; search results appear in place of the list.

```
+--------------------------------------+   +--------------------------------------+
| Settings                             |   | ( ← ) Playback                       |
| ( Search settings ................ ) |   |                                      |
| (play)  Playback                  >  |   | ReplayGain                           |
|         Crossfade, ReplayGain        |   | Match loudness between tracks.       |
| (spk)   Audio output              >  |   | ( Off | Track | Album )              |
|         Device, bit-perfect, USB DAC |   |                                      |
| (eq)    Equalizer                 >  |   | Crossfade                            |
|         Parametric EQ and profiles   |   | Fade between tracks.  [ Off     v ]  |
| (lib)   Library                   >  |   | (DropdownMenu: Off, 2 … 12 s)        |
|  … 11 groups; the list scrolls       |   | Scan ReplayGain automatically  [ on ]|
|    on short screens                  |   | [ Scan now ]                         |
+--------------------------------------+   +--------------------------------------+
   S13 index (search above the list)          a group page; back returns to the index
```

**Equalizer group** (a page of its own, UX-D23, answers Q-S1). Frame today: `iced-19`.

```
|  Equalizer                                                                    Equalizer [ on ]   |
|  Profile [ Harman v ]   [ Save as… ] [ Import… ] [ Export… ] [ Reset ] [ Delete ]                 |
|  +--------------------------------------------------------------------------------------------+ |
|  | response graph (CustomPainter from Rust curve points; light line = target, bold = result)  | |
|  +--------------------------------------------------------------------------------------------+ |
|  Preamp  ░░░░░●░░░░░ -3.5 dB      Auto preamp [ on ]                                              |
|  Band   Type        Frequency   Gain       Q                                                      |
|   1     Peak v      [ 60 Hz ]   [ +2.0 ]   [ 1.0 ]        ( x )                                  |
|  [ + Add band ]                                                                                   |
```

PEQ is the only equalizer in 2.0.0: **there is no graphic (10-band) EQ** (UX-D24; `EqPreset` and `EqGains` stay in the
file and are sanitised, no UI). On Compact the band table becomes one expandable card per band.

### 4.9 S14 Stats and S15 Recap

**Expanded.** Frame today: `iced-21`, `iced-22`.

```
|        |  Stats                                              [ Open recap ]  ( ⋮ )                |
|        |  ( Week | 4 weeks | 6 months | Lifetime )    [ Pick month or year… ]    < March 2026 x > |
|        |  [ Overview ][ Tracks ][ Artists ][ Albums ][ History ]                                  |
|        |  +--------+ +--------+ +--------+ +--------+ +--------+ +--------+                       |
|        |  | 12 h   | | 340    | | 128    | | 41     | | 33     | | 21 days|    KPI Cards          |
|        |  | Listen | | Plays  | | Tracks | | Artists| | Albums | | Active |                       |
|        |  +--------+ +--------+ +--------+ +--------+ +--------+ +--------+                       |
|        |  Activity (bar chart, CustomPainter)        When you listen (clock)    Weekdays          |
```

**Compact**

```
+--------------------------------------+
| Stats                      ( ⋮ )     |   ⋮ = Open recap (when due), Import / Export / Clear history
| ( Week | 4 weeks | 6 months | …→ )    |   range row scrolls; "Pick month or year…" is its last item
| [ Overview ][ Tracks ][ Artists ] …→ |   scrollable TabBar
| +--------+ +--------+                |
| | 12 h   | | 340    |   KPI cards in a 2-column grid
| | Listen | | Plays  |
| +--------+ +--------+                |
| Activity (bar chart, full width)     |
+--------------------------------------+
```

- **One time control (UX-D25, answers audit I-T1).** The rolling ranges are a `SegmentedButton` with *empty selection
  allowed*; "Pick month or year…" opens a picker and then shows one `InputChip` "March 2026 ✕" while the segmented
  control shows no selection. Exactly one range is ever active and it is named on screen.
- **⋮ menu** (the History tools, entry points to the dialogs of Settings → History and recaps): "Import history…",
  "Export history…", "Clear history…". The History tab lists per-source entries with a remove action.
- **Recap:** a dismissible `Card` appears at the top when `Event::History::RecapDue` fired; "Open recap" opens the story
  (`Dialog.fullscreen`: segmented progress strip at the top, tap/click right or left to advance or go back, `Esc`
  closes, `MarkRecapSeen` when the user leaves the last slide or dismisses the card). Charts are drawn with
  `CustomPainter` from `stats()` / `recap(request)` data (no chart package).
- **Compact:** the range row scrolls horizontally, KPI cards form a 2×3 grid, charts stack, tabs become a scrollable
  `TabBar`, "Open recap" is the first action of the app bar's overflow when due and a card otherwise.

### 4.10 S16 Onboarding and the first-run states

No iced screen exists for this (audit I-E1). Shown while no library source exists and the library is empty.

```
+--------------------------------------------------------------------------------------+
|                                                                                      |
|                      (library_music icon in a tonal surface)                         |
|                      Add your music                                                  |
|                      Azurose reads the folders you choose and keeps them up to date. |
|                      [ Choose folders ]      Drop folders or files anywhere to add them. |
|                      Skip for now                                                    |
+--------------------------------------------------------------------------------------+
```

- **Per platform:** Linux, Windows: "Choose folders" opens the folder picker (portal on Linux) then starts a scan
  (`Library::ScanFolders`). Android: the screen asks for media access ("Allow access to your music", then
  `AndroidUseMediaStore` on, scan). iOS: "Choose a folder" (security-scoped bookmark). The copy is one ARB set per
  platform key.
- After a folder is chosen the user lands in Library with the **scan banner** (§8.4) and the Albums empty state shows
  "Scanning" instead of "Add music".
- **Empty library elsewhere** (UX-D26, answers Q-X3): every destination shows one empty state built from the same
  parts (icon, title, one sentence, one `FilledButton`): Library tabs (all three, including Artists): "Add music";
  Playlists: shows only the Add music state while the library is empty (the default smart playlists exist in the data
  but are listed once the library has tracks; audit I-E6); Search: "Your library is empty" + Add music; Stats: the
  stats empty state (§8.1); Settings: unaffected.
- **Skip for now** goes to Library with the empty state; it is not repeated on the next launch.

### 4.11 Overlay layouts that matter for the rest of the spec

- **Context menu (O1)** wide: `MenuAnchor` with sections divided by a rule, in the catalogue order of §7.1: *play
  group*, *library group*, *navigate group*, then a **danger group** (Remove from library, Delete playlist) in the
  error role at the bottom. On Compact the same items form a modal bottom sheet (long-press or ⋮) with a header showing
  the item's cover and title.
- **Add-to-playlist picker (O3)** (a `Dialog` on Medium and up, a modal bottom sheet on Compact): a search field, "New playlist…" first, then every playlist as a `CheckboxListTile`
  with its track count. A checked row means "already in this playlist"; **toggling adds or removes** and the row's
  subtitle changes to "Added" or "Removed" with a polite announcement (fixes audit I-P3). A multi-track selection adds
  with `Collections::AddTracksToPlaylist`; a single track toggles with `TogglePlaylistTracks`. The picker stays open
  until `Esc`.
- **Tag editor (O5)** as in `iced-08`: fields Title, Artist, Album, Album artist, Year, Track number, Disc number;
  cover change/remove/fetch, lyrics; "Only changed fields are written into the files". Errors show per field; closing
  with unsaved changes asks "Discard changes?" (`AlertDialog`). Save is `Tags::Save`; failures arrive in
  `Event::Tags::Saved { failed }` and are listed in the dialog, not in a toast.
- **Lyrics batch (O6)** as in `iced-25`: targets, save target (sidecar, embedded, both), providers, "Skip tracks that
  already have lyrics"; while it runs the dialog shows `LinearProgressIndicator` + the log (`LyricsBatchProgress`) and
  can be minimised to a banner (`CancelBatch`).
- **Missing files (O9)**: after a scan with missing tracks (`Event::Library::MissingTracks { count, roots }`) a banner
  reads "{count, plural, one {1 track is missing from your folders} other {# tracks are missing from your folders}}" with
  "Review" and "Dismiss". "Review" opens a dialog: title "Remove missing tracks?", body "Azurose can't find these files
  any more. Removing them also removes them from playlists. Your other files are not touched." Actions: "Keep" and
  "Remove" (`PruneMissing { roots }`, which is force-prune today). A removed drive or unmounted volume must not be
  presented as deleted files: when the engine reports a *suspect* root, the body says "These files are on a folder or
  drive Azurose can't reach right now: {root}. They are kept until it comes back." and the destructive action is
  labelled "Remove anyway" (ADR 0001 C2 asks for this wording; the event does not separate the two cases yet:
  **GAP-E5**).

---

## 5. Flows for the four pain points and the acceptance metrics

### 5.1 Targets against the baselines

Every target below meets the §3.7 target and is **equal to or better than** its baseline (plan §3.7), with **two stated
exceptions: Compact T6 and Expanded T4c with the pane closed** (see the notes under the table). Several are *equal*, not better, and say so. Desktop baselines
are measured on iced 1.0.0 (`docs/UX_AUDIT.md` §6.1); compact baselines are inferred from the Compose source
(`docs/UX_AUDIT.md` §6.2, **[I]**, no device was run), so WP6.5 re-baselines them. WP5.15 measures the Expanded column on the
Flutter app and records the result in this file; WP6.5 does the Compact column.

| # | Task | §3.7 target | iced 1.0.0 baseline | **Expanded target (spec)** | Compose 1.0.1 [I] | **Compact target (spec)** |
|---|---|---|---|---|---|---|
| T1 | Play an album from Library | ≤ 2 | **1** (hover ▶) | **1**: hover (▶) on the card, or focus the card and `Enter` | 2 | **2**: tap the album, tap Play |
| T2 | Find and play a track by name | `Ctrl+F`, type, `Enter` | `Ctrl+F` + type + 1 click (2 + type) | **`Ctrl+F`, type, `Enter`** (2 + type, no pointer) | 3 + type | **2 + type**: Search tab (field already focused), type, tap the result row |
| T3a | Add the current track to a playlist | ≤ 3 | **2** | **2**: (+pl) on the player bar, pick the playlist (`Ctrl+P` then arrows and `Enter` by keyboard) | 4 | **3** from any tab: tap the mini player, tap (+pl) in the full player's header, pick |
| T3b | Add a selected track | ≤ 3 | **2** | **2**: (+) on the hovered row, pick (or right-click, "Add to playlist…", pick = 3 for menu users) | 3 | **3**: ⋮, "Add to playlist", pick |
| T3c | Add several tracks | ≤ 3 | not a selection; 2 × N | **2** from an existing selection: "Add to playlist" in the selection bar, pick. Building the selection costs N clicks, or 2 with a `Shift`-range | not possible | **2** from an existing selection (bar, pick). Building it costs a long-press plus N − 1 taps |
| T4a | Remove a queue item | 1 action + Undo | **2**, no undo | **1** with the pane open (hover (x)), **2** when it was closed (`Q`, then (x)); **Undo** | 3, no undo | **3** (tap the mini player, Up next, swipe or (x)); **2** when the last used tab is Up next; **Undo** |
| T4b | Reorder a queue item | 1 drag, undoable | impossible | **1 drag** (or `Alt+↑/↓`); **Undo** | 3 | **3** (expand, Up next, drag); 2 with last tab remembered |
| T4c | Clear the queue | — | **2**, no confirm, no undo | **2** with the pane open: pane ⋮, "Clear queue"; **3** with it closed: `Q`, ⋮, "Clear queue"; **Undo**. Needs GAP-E3 (§4.6) | 4 (confirm) | **4**: expand, Up next, ⋮, "Clear queue"; **Undo** |
| T5 | Switch output device or toggle bit-perfect | ≤ 2 from the chip | **2** (no chip) | **2**: click the chip, pick the output | 3 | **3**: expand, tap the chip, pick (USB DAC `Switch` on Android) |
| T6 | Change any setting by name | search + ≤ 1 | no search; 2 to 4 + scroll; some not in Settings | **2 + type**: Settings (or `Ctrl+,`), type, act on the result row | Settings + scroll + control = 3 | **3, no scroll**: Settings, tap a group, control. With search: Settings, tap the field, type, act = **3 + type**. **Exception:** Compose is 2 steps + a scroll; counting the scroll as a step they are equal, counting steps only this is +1 (note below) |
| T7 | Keyboard coverage of the catalogue | 100 % | 0 of about 20 | **100 %** (§7.1, §9: every action has a shortcut or is reachable through `Menu` / `Shift+F10`) | n/a | n/a (hardware keyboards follow §9, not measured) |

**WP5.15 Measured Results (Expanded, 1920×1080, Flutter release + `app/test/ux_acceptance/ux_metrics_test.dart`, 2026-12-14):**
All **11/11 §3.7 tasks pass** (13 test cases, 0 skipped):
- **T1:** 1 (target 1) ✅ · **T2:** 2 + type (target 2 + type, focus asserted) ✅
- **T3a:** 2 via player-bar `(+pl)` + pick & global `Ctrl+P` (target 2) ✅ · **T3b:** 2 via row hover `(+)` + pick (target 2) ✅ · **T3c:** 2 via `SelectionBar` "Add to playlist…" + pick (target 2) ✅
- **T4a:** 1 open / 2 closed + Undo verified ✅ · **T4b:** 1 drag + Undo verified ✅ · **T4c:** 2 open / 3 closed + Undo verified ✅
- **T5:** 2 (3 raw presses including `DropdownMenu` open, target 2) ✅ · **T6:** 2 + type (focus asserted, target 2 + type) ✅
- **T7:** 29/29 distinct actions (**100 %**), real keyboard menu/chord verification across all 6 catalogue surfaces + detail/player surfaces (53/53 entries wired after `QueueRowTile` `onGoToAlbum`/`onGoToArtist`) ✅
- **§7 release build (headless GPU, Skia/GL, 983 tracks):** cold start median **432.5 ms** (≤ 639 ms), idle PSS **221.2 MB** (< 270 MB), playing 16/44.1 FLAC PSS **237.0 MB** (< 327 MB), fullscreen PSS **178.2 MB** (< 441 MB, WP5.3), idle CPU **0.00 %** (< 1 %), release bundle **45.95 MiB**.

**Equal, not better, by design.** Expanded: T2 (no pointer needed), T3a, T3b, T4a when the pane is closed, T4c with the
pane open (it can be undone and keeps playing) and T5. Compact: T1, T3b, T4c and T5. The gain on those rows is not step
count: it is keyboard reach, Undo, or an always-visible chip.

**One more trade-off (Expanded T4c, pane closed).** iced reaches "clear" in 2 steps because its queue is a popup that
opens on the way; here the pane has to be opened first (`Q`), so the closed-pane count is **3**, one worse than iced. With
the pane open it is 2. The spec accepts this (the pane is one key away, and the clear is undoable and keeps playing);
it is listed in §13 for the owner.

**The one trade-off (Compact T6).** Compose reaches a setting in 2 steps plus a scroll through one long page of 11
panels. The spec splits Settings into 11 short group pages so nothing needs a scroll to find, which makes it 3 steps. If
the owner counts a scroll as free, this is a regression of one step; if a scroll counts as a step, it is equal. The
alternative, one long page like Compose, is exactly the pain point the owner named (P1). Listed in §13 for the owner.

### 5.2 Pain point 1: Settings (P1)

**Design in one line:** 11 groups named by what the user wants to do, a search field that finds the real control, one
sentence per setting, and no important control left outside Settings (backup, history tools, audio options).

1. *Change a named setting.* Wide: click Settings (or `Ctrl+,`) → the search field is focused → type "tray" → the row
   "Minimize to tray when closing" appears with its real control → act. = **2 + type**. Compact: Settings → tap the
   field → type → act.
2. *Browse.* Settings → pick a group (list on the left) → rows are in a single scroll, each with its description.
3. *Find backup.* Settings → "Backup and restore" (also: Playlists ⋮ → "Backup and restore…"). The export/import
   dialogs (O9) are the same from both entries.
4. *Find history tools.* Settings → "History and recaps" (also: Stats ⋮). Same dialogs.
5. *Change audio quickly while playing.* Click the output chip → the Audio panel (§2.4) holds output, EQ switch,
   ReplayGain and crossfade; the same controls are in Settings → Playback / Audio output / Equalizer and write the
   same setting.
6. *First-close prompt.* The "Background play" prompt (O11) writes `MinimizeToTray`; Settings → Integrations shows the
   resulting choice ("Ask / Minimize to tray / Quit") so there is one place to change it afterwards (audit I-S6).

### 5.3 Pain point 2: Queue and now playing (P2)

1. *See what plays next, anywhere.* `Q` (or the bar's Queue button) opens the pane: Now playing, Play next, Next from
   {source}. It stays next to whatever page is open (fixes audit I-Q5).
2. *Add a track.* Row menu or `Shift+Enter` → "Add to queue" (end of Play next) or `Ctrl+Enter` → "Play next" (front of
   Play next). A snackbar says "Added to queue" with **Undo** (UI-owned, §10.4).
3. *Remove.* Hover (x) or `Delete` → the row disappears at once, snackbar "Removed from queue" + Undo (needs GAP-E4).
4. *Reorder.* Drag the handle, or `Alt+↑/↓`; within the section only.
5. *Clear.* Pane ⋮ → "Clear play next" or "Clear queue" (the playing track keeps playing once GAP-E3 lands; until then
   the entries that would stop it are hidden, §4.6); Undo snackbar.
6. *Save.* Pane ⋮ or footer → "Save queue as playlist…" → name → created.
7. *Check the output.* The chip is always on the bar; Compact shows "Bit-perfect" or "Direct" in the mini player line and
   the chip in the full player.
8. *Lyrics.* `L` opens the pane on Lyrics; click a line to seek.

### 5.4 Pain point 3: Navigation (P3)

1. The same five destinations in the same order on every class and platform (§2.1). Stats is always there.
2. `Ctrl+1`…`Ctrl+5` switch destination; `Alt+←` is back (pops a detail, else goes to Library; §2.3); `Esc` only closes layers.
3. Library has the same three tabs on desktop and mobile; the Tracks view exists everywhere. `Alt+1/2/3` switch tabs.
4. The full player never hides the navigation on wide windows (UX-D7).
5. **Drag and drop (desktop, UX-D27, WP5.14).** Dragging tracks or albums (a multi-selection drags as one item with a
   count badge) offers three targets: a playlist row (master list of S5) adds to that playlist; the Playlists rail
   item **spring-loads** (the page switches after 600 ms of hovering so the rows become reachable); the Up next pane
   (dropping on the Play next section adds at the drop position with `InsertIntoQueue` then `MoveInQueue`; elsewhere in
   the pane appends). Dropping files or folders from the file manager anywhere on the window imports them
   (`Library::ImportPaths`); a full-window drop overlay says "Drop to add to your library". Drag is a convenience:
   every drop target has a menu equivalent.

### 5.5 Pain point 4: Search and filtering (P4)

1. *Global search.* `Ctrl+F` or `/` → field focused on the Search destination → type; results update per keystroke
   (cancelled and replaced when the query changes, the engine drops cancelled futures) → `Enter` plays the top hit;
   `↓` moves into the results; `Shift+Enter` queues; `Ctrl+Enter` plays next.
2. *Filter a library view.* In Albums, Artists or Tracks: type in the Filter field (substring and word matching on that
   tab's own fields) and tap chips. The count in the Play button's tooltip changes with the filter.
3. *Find quality.* Tracks shows the Quality column; chips Hi-res, Lossless, DSD narrow it (UX-D10).
4. *Recent searches.* Shown on the empty Search page.

**Filter chips, definitions (UX-D10, answers Q-F3):**

| Chip | Tracks tab | Albums tab | Artists tab |
|---|---|---|---|
| Favorites | the track is a favorite | the album contains a favorite track | not shown |
| Hi-res | a **lossless** file (below) with bit depth > 16 **or** sample rate > 48 kHz (24/48 counts); DSD has its own chip | contains such a track | not shown |
| Lossless | `TrackSummary.codec` is FLAC, ALAC, PCM (WAV), AIFF, WV (WavPack) or APE; DSD has its own chip | contains such a track | not shown |
| DSD | DSD files (`dsd` feature) | contains such a track | not shown |
| Recently added | added within the last 30 days | album added within the last 30 days | not shown |

The codec comes from the scanner's `codec_name`, which tells ALAC from AAC inside `.m4a` (ALAC when a bit depth is reported); lossy files are never Hi-res because Hi-res requires a lossless codec. Chips combine with AND, are per tab, and are reset by "Clear filters" (shown when anything is active). The DSD chip is
hidden when the library has no DSD files. All of this needs the query extension **GAP-Q1**.

---

## 6. Final settings map

Source of truth for the inventory: `docs/UX_AUDIT.md` §7.2 (56 desktop typed fields), §7.3 (42 Android typed fields plus
six device-local keys) and §7.4 (controls that are actions). **Every key appears below exactly once**: as a control,
as UI state (§6.6) or as a legacy key (§6.7). Rows are `ListTile`s; "Platforms" is the capability filter (§2.7).
Settings write through `Settings::Update(AppSettings)` (a whole-struct command), so the settings notifier sends one
update per change and reads `Snapshot.settings_generation`.

### 6.1 Group list and order

| # | Group | Short summary shown on Compact | Platforms |
|---|---|---|---|
| 1 | Playback | Crossfade, ReplayGain | all |
| 2 | Audio output | Output device, bit-perfect, USB DAC | Linux, Windows, Android (iOS: hidden) |
| 3 | Equalizer | Parametric EQ and profiles | all |
| 4 | Library | Folders, scanning | all |
| 5 | Appearance | Theme, accent, animations | all |
| 6 | Online sources | Artwork, artist pictures, lyrics | all (YTM rows hidden until P10) |
| 7 | Integrations | Tray, Discord | Linux, Windows (hidden elsewhere) |
| 8 | History and recaps | Listening history, recaps | all |
| 9 | Backup and restore | Backup, playlist import and export | all |
| 10 | Advanced | Graphics, battery | Linux (GPU, display), Android (battery); hidden when empty |
| 11 | About | Version, licenses, shortcuts | all |

### 6.2 Fields by group

**1 Playback**

| Key | Control and label | Notes |
|---|---|---|
| `ReplayGain` | `SegmentedButton` "ReplayGain": Off / Track / Album | Also in the Audio panel (O4) |
| `CrossfadeSeconds` | "Crossfade": `SegmentedButton` with seven segments Off · 2 · 4 · 6 · 8 · 10 · 12 s (the engine's `CROSSFADE_CHOICES`; any other stored value is normalised to Off); a `DropdownMenu` over the same seven values on Compact, where seven segments do not fit | Also in O4. **Disabled with the subtitle "Not available with direct output" while direct output is active** (the engine ignores crossfade then). Desktop and Android are one control |
| `AutoReplayGain` | `Switch` "Scan ReplayGain automatically" | |
| action | `FilledButton.tonal` "Scan ReplayGain now" (`Library::ScanReplayGain`) with a "Cancel" while running (`CancelReplayGain`) | Progress via `LinearProgressIndicator` |

**2 Audio output**

| Key | Control and label | Platforms | Notes |
|---|---|---|---|
| `AudioDevice` | `DropdownMenu` "Output device": "System default (shared)" plus each device; direct ones carry a "Bit-perfect" tag | Linux, Windows | Also the Audio panel list. `Audio::SelectOutput`, `RefreshDevices` on open |
| `DirectVolumeBridge` | `DropdownMenu` "Volume keys with direct output" (the existing enum values) | Linux | Subtitle explains the ALSA/PipeWire bridge in one line |
| `AndroidUsbBitPerfect` | `Switch` "Direct USB DAC" | Android | Status line from `DirectStatus` (No DAC, Permission required, Active, Failed, Unsupported rate) |
| `AndroidUsbDsdMode` | `DropdownMenu` "DSD playback": Auto / Native / DoP / PCM | Android, shown when the USB switch is on | |
| `AndroidUsbWarmupMs` | `DropdownMenu` "Start-up silence": Off … 1 s | Android, under an **Advanced** expander of this group | |
| `AndroidUsbKeepAlive` | `Switch` "Keep the DAC awake in the background" | Android, same expander | Subtitle links to "Battery optimization" (group 10) |

**3 Equalizer** (own page, §4.8)

| Key | Control | Notes |
|---|---|---|
| `EqEnabled` | `Switch` "Equalizer" (desktop meaning: parametric EQ on, WP2.4) | Also in O4 |
| `PeqProfile` | The active profile and its bands (edited on the page) | |
| `PeqProfiles` | "Profile" `DropdownMenu`; actions Save as, Import (APO / AutoEQ), Export, Reset, Delete | `Audio::ApplyPeqProfile`, `SavePeqProfile`, `DeletePeqProfile`, `ImportPeqFile`, `ExportPeqFile` |

**4 Library**

| Key | Control and label | Platforms | Notes |
|---|---|---|---|
| `LibraryFolders` | "Library sources" list with a "Remove" per row and "Add folders" / "Add files" buttons | desktop | One list with a platform picker (answers Q-S7); `RemoveFolder`, `ScanFolders`, `ScanFiles` |
| `AndroidSafTrees` | Same list, rows are the chosen document trees; "Add folder" | Android | Device-local, never exported |
| `AndroidUseMediaStore` | `Switch` "Include music found by Android" | Android | Device-local |
| `WatchFolders` | `Switch` "Watch folders for changes" | desktop | |
| `ScanOnStartup` | `Switch` "Scan on startup" | all | |
| action | `FilledButton.tonal` "Rescan library" (`Library::Rescan`) with "Cancel scan" while running (`CancelScan`) | all | Same as `F5` |
| action | "Remove missing tracks…" (opens the O9 dialog, §4.11) | all | Only enabled after a scan reported missing tracks |

**5 Appearance**

| Key | Control and label | Platforms | Notes |
|---|---|---|---|
| `ColorScheme` | `SegmentedButton` "Theme": System / Light / Dark | all | |
| `AccentFromCover` | `Switch` "Use the cover's color" | all | |
| `EnableAnimations` | `Switch` "Animations" | all | Subtitle: "Also follows your system's reduce-motion setting" |
| `ShowTitlebar` | `Switch` "Show window buttons" | Linux, Windows | |
| `ui.locale` (UI state, §6.6) | `SegmentedButton` "Language": System / English / Tiếng Việt | all | Stored under `ui.` in the settings `extra` map (never backed up); live switch without restart (WP5.17) |

**6 Online sources** (providers are shown in their fixed priority order; reordering is not offered, which keeps the
stored booleans valid, UX-D28)

| Key | Control and label | Notes |
|---|---|---|
| `ArtworkItunes`, `ArtworkDeezer`, `ArtworkMusicbrainz`, `ArtworkDiscogs` | Four `Switch`es under "Album artwork" | Actions: "Resync covers" (`Library::ResyncCovers`) |
| `ArtistDeezer`, `ArtistNetease`, `ArtistTheaudiodb`, `ArtistFanart`, `ArtistDiscogs` | Five `Switch`es under "Artist pictures" | Action "Refresh artist pictures" (**GAP-B3**) |
| `LyricsLrclib`, `LyricsNetease`, `LyricsKugou`, `LyricsOvh` | Four `Switch`es under "Lyrics" | Action "Fetch lyrics for the library…" (opens O6, `Lyrics::StartBatch`) |
| `DiscogsToken`, `TheaudiodbKey`, `FanartKey` | One `ExpansionTile` "API keys" (collapsed) with three obscured text fields | Key-state helper ("Using your key", "Using the built-in key", "Needs a key") |
| `YtmEnabled`, `YtmQuality`, `YtmAutoplayRadio`, `YtmVideoMaxHeight`, `YtmDiscordButton` | A "YouTube Music" row with its options; `YtmDiscordButton` is its `Switch` "Add a YouTube Music button to Discord" (it is a YTM option, so it lives with the other YTM rows, not in Integrations) | **Hidden until P10** (decided, plan WP4.8 note) |

**7 Integrations** (desktop only)

| Key | Control and label | Notes |
|---|---|---|
| `EnableTray` | `Switch` "Show a tray icon" | Hidden when the platform reports no tray |
| `MinimizeToTray` (`Option<bool>`) | `DropdownMenu` "When closing the window": Ask / Minimize to tray / Quit | `None` = Ask; it is also what the first-close prompt writes |
| `EnableDiscordRpc` | `Switch` "Show what I'm playing on Discord" | Status from `Platform::DiscordRpcStatus` |
| `DiscordFetchArtwork` | `Switch` "Show album covers on Discord" | Lives here (answers Q-S4); subtitle "Uses the artwork providers in Online sources" |
| `DiscordClientId` | **No control.** File-only (decided); environment `AZUROSE_DISCORD_CLIENT_ID` still works | |

**8 History and recaps**

| Key | Control and label | Notes |
|---|---|---|
| `ListeningStats` | `Switch` "Keep listening history" | Turning it off keeps the data and shows the Stats off state (§8.1) |
| `RecapPopups` | `Switch` "Show monthly and yearly recaps" | Disabled with "Turn on listening history first" when stats are off |
| actions | "Import history…" (`History::ImportListens`), "Export history…" (`ExportListens`, JSONL or CSV), "Clear history…" (`ClearListens`, confirm) | Same dialogs as Stats ⋮ |

**9 Backup and restore** (actions only)

| Control | Engine command | Notes |
|---|---|---|
| "Export backup…" | `Playlists::ExportCollectionsZip` | Playlists, stats, settings and listens (ADR 0001 rules) |
| "Import backup or playlist…" | `ImportPlaylistM3u` for M3U/M3U8; for ZIP, `inspect_backup_zip` first (**GAP-B5**: core has it, the bridge does not expose it), then `Playlists::ImportCollectionsZip { replace }` | **One** entry (UX-D14, answers audit I-P1). The file decides the dialog, because `ExportPlaylistZip` and `ExportCollectionsZip` write the same container: **a single-playlist ZIP** (`is_single_playlist_export`) adds that playlist, no choice (`replace: false`); **a full backup** offers "Merge" (default, adds what is missing) and "Replace"; **Replace is offered only for a full backup**, and `replace: true` replaces *all* collections (favorites, playlists, smart playlists; `backup/apply.rs`), so it confirms (§8.3). The body names what the file holds ("{playlists} playlists, {liked} favorites, listening history, settings"). Until GAP-B5 lands, every ZIP imports as Merge and Replace is hidden |

**10 Advanced**

| Key | Control and label | Platforms | Notes |
|---|---|---|---|
| `GpuPreference` | `DropdownMenu` "Graphics processor" | Linux | "Applies after restart" |
| `DisplayBackend` | `DropdownMenu` "Display backend" | Linux | "Applies after restart" |
| action | "Battery optimization" (opens the system screen) | Android | |

Diagnostics and logs are **not** in 2.0.0 (UX-D22): neither app has them and the §3.7 map lists them as a draft only.

**11 About**

Version and build, "Open source licenses" (the official `showLicensePage`), "Keyboard shortcuts" (opens O10, the single
copy of the list; the Settings → Shortcuts tab is removed, UX-D29), project link.

### 6.3 Capability visibility in one table

| Row or group | Linux | Windows | Android | iOS |
|---|---|---|---|---|
| Audio output (device list, volume bridge) | yes | yes | no (USB rows only) | hidden |
| USB DAC, DSD, start-up silence, keep-alive | no | no | yes | no |
| Library folders / watch | yes | yes | no (SAF + MediaStore) | folders only (bookmarks) |
| Integrations group | yes | yes (Discord; tray when available) | hidden | hidden |
| `ShowTitlebar`, Advanced graphics | yes | titlebar only | no | no |

### 6.4 The YTM rows and Q-S3

`YtmEnabled`, `YtmQuality`, `YtmAutoplayRadio`, `YtmVideoMaxHeight` and `YtmDiscordButton` are all in Online sources
(the "YouTube Music" row), **hidden** until P10; they are listed here so the mapping is complete.

### 6.5 Controls with no key

Version and licenses are information; Add folders/files, Rescan, Scan ReplayGain, Resync covers, Refresh artist
pictures, Batch lyrics, EQ import/export, backup, history import/export/clear, battery optimization are actions listed in
their group above. First-close "Background play" is the `MinimizeToTray` row (group 7).

### 6.6 UI state: never shown in Settings

These keep their keys in the settings file for compatibility, are read and written by the screens that own them, and
**never** appear in Settings or settings search.

| Key | Owner screen | What it stores |
|---|---|---|
| `Volume` | player bar | last volume (decided; the slider is the control) |
| `LibrarySort` | S2 toolbar | current sort |
| `LibraryView` | S2 tabs | last Library tab (Albums / Artists / Tracks) |
| `SidebarVisible` | Large rail | extended vs collapsed rail (was an unused key in iced; UX-D2 gives it this meaning) |
| `RecapSeenMonth`, `RecapSeenYear` | S14/S15 | which recap was shown (`History::MarkRecapSeen`) |
| `MiniX`, `MiniY` | mini-player window | window position |
| `YtmConnectBannerDismissed`, `YtmVideoPanelHintShown` | YTM (P10) | dismissals |
| `YtmVideoPanelHidden` | YTM video panel | panel toggle (decided: UI state) |

New UI state that has no key yet (recent searches, pane tab and open state, per-tab view mode) needs a home:
**GAP-U1**.

### 6.7 Legacy and device-local keys with no control

| Key | Treatment |
|---|---|
| `EqPreset`, `EqGains` | Kept typed and sanitised in the file, **no UI**; there is no graphic EQ in 2.0.0 (UX-D24) |
| `PeqEnabled`, `PeqPreampDb`, `PeqAutoPreamp`, `PeqActiveProfile`, `PeqBands` | Android 1.0.1 PEQ keys, dropped on load by the unified core (ADR 0001 C1); the preamp and auto-preamp controls are part of the unified PEQ profile on the Equalizer page |
| `extra` | Compatibility bag, not a setting |
| `AndroidKnownVolumeRoots`, `AndroidBackupSourceRoots` | Device-local, never exported, no UI |

---

## 7. Action catalogue

One catalogue, defined once in `core/actions/` (planned; WP5.0): `TrackActions`, `AlbumActions`, `ArtistActions`,
`PlaylistActions` each produce menu entries, shortcuts and command builders. **Every surface (context menu, bottom sheet,
row buttons, selection bar, ⋮ overflow, keyboard) renders the same entries in the same order** (plan principle 9).
Feature code never builds its own menu.

### 7.0 Conventions

- **Engine command** names are the real enums of `crates/azurose-engine/src/protocol/command/` (`Transport::…`,
  `Audio::…`, `Collections::…`, `Playlists::…`, `Library::…`, `Tags::…`, `Lyrics::…`, `History::…`, `Settings::…`).
  **Queries** are `albums_page`, `artists_page`, `tracks_page(scope, …)`, `search`, `queue_page`, `collections()`,
  `stats()`, `recap`. "UI only" means a route change or a view toggle. **GAP-…** means nothing exists yet (§15).
- The engine takes `PlayableTrack` values. The bridge accepts track keys, album keys and a `TrackScope` and builds the
  list in Rust (**GAP-B1**), so Dart never ships a whole library or a long list across FFI (plan §8). The catalogue
  names the engine command the bridge finally issues.
- "Menu" = reachable from the context menu (`Menu` key or `Shift+F10`, right-click, long-press, ⋮). Every action is in
  the menu, so every action is reachable by keyboard (T7). A shortcut in the third column is an *additional* direct
  path. Shortcut scopes are in §9.
- Order inside a menu: **play group** (Play, Shuffle, Play next, Add to queue) → **library group** (Add to favorites, Add to
  playlist, Remove from playlist or queue, Edit) → **navigate group** (Go to…) → **danger group** (below a divider, error
  role).

### 7.1 Catalogue by item type

**Track** (rows in Tracks, album, playlist, search, queue; the current track in the bar)

| Action | Reachable from | Shortcut | Engine command / query |
|---|---|---|---|
| Play | double-click, Enter, row ▶ | `Enter` | `Transport::PlaySource { source, tracks, start }` (the list the row belongs to, from this row) |
| Play next | menu, selection bar | `Ctrl+Enter` | `Transport::InsertPlayNext` |
| Add to queue | menu, selection bar | `Shift+Enter` | `Transport::InsertIntoQueue` |
| Add to / Remove from favorites | row ♡, menu, bar | `Ctrl+L` | `Collections::ToggleLike`; `ToggleLikeTracks` for selections |
| Add to playlist… | row (+), menu, bar (+pl), selection bar | `Ctrl+P` | `Collections::TogglePlaylistTracks` (toggle), `AddTracksToPlaylist` (selection), `CreatePlaylistWithTracks` ("New playlist…") |
| Remove from this playlist (playlist rows) | row (x), menu | `Delete` | `Collections::RemoveTrackFromPlaylist`; Undo = `AddTracksToPlaylist` + `SetPlaylistOrder` |
| Remove from queue (queue rows) | row (x), menu | `Delete` | `Transport::RemoveFromQueue(QueueRef)`; Undo **GAP-E4** |
| Move up / down (queue and playlist rows) | handle, menu | `Alt+↑` / `Alt+↓` | `Transport::MoveInQueue` (same section only, **GAP-E2** for across); `Collections::SetPlaylistOrder` |
| Play now (queue rows) | click, Enter | `Enter` | `Transport::JumpToQueue(QueueRef)` |
| Go to album / Go to artist | menu | via menu | UI only |
| Edit tags… | menu, selection bar | `Ctrl+E` | `Tags::Save` through the editor (O5) |

**Album**

| Action | Reachable from | Shortcut | Engine command / query |
|---|---|---|---|
| Open | card click, menu | `Alt+Enter` | UI only (route to S3) |
| Play | card (▶), detail button, menu | `Enter` | `Transport::PlaySource { source: Album, tracks }` from `tracks_page(Album(key))` |
| Shuffle | detail button, menu | via menu | `Transport::PlaySource { …, shuffle: Some(true) }` |
| Play next | menu, selection bar | `Ctrl+Enter` | `Transport::InsertPlayNext` |
| Add to queue | menu, selection bar | `Shift+Enter` | `Transport::InsertIntoQueue` |
| Add all to favorites | detail ♡, menu | `Ctrl+L` | `Collections::ToggleLikeTracks` |
| Add to playlist… | menu, selection bar | `Ctrl+P` | `Collections::AddTracksToPlaylist` |
| Go to artist | menu | via menu | UI only |
| Edit album tags… | menu, selection bar | `Ctrl+E` | `Tags::Save { paths, album_key, edit }` |
| Reorder tracks (unnumbered albums) | handle on detail rows | `Alt+↑/↓` | `Collections::SetAlbumOrder` |
| Remove from library… (**danger**, confirm) | menu bottom, selection bar ⋮ | `Shift+Delete` | `Library::DeleteAlbums(Vec<(name, artist)>)` |

**Artist**

| Action | Reachable from | Shortcut | Engine command / query |
|---|---|---|---|
| Open | card or row click, menu | `Alt+Enter` | UI only (route or detail pane) |
| Play / Shuffle | detail buttons, menu | `Enter` / via menu | `Transport::PlaySource { source: Artist, … }` from `tracks_page(Artist(key))` |
| Play next / Add to queue | menu | `Ctrl+Enter` / `Shift+Enter` | `Transport::InsertPlayNext` / `InsertIntoQueue` |
| Change picture / Reset picture | menu | via menu | **GAP-B3** |

**Playlist** (custom), **Favorites**, **Smart playlist**

| Action | Applies to | Reachable from | Shortcut | Engine command / query |
|---|---|---|---|---|
| Open | all | row click, menu | `Alt+Enter` | UI only |
| New playlist… / New smart playlist… | (list) | S5 header and "+" rows, Compact FAB, O3 "New playlist…" (O7 name dialog) | via menu | `Collections::CreatePlaylist(name)` (`CreatePlaylistWithTracks` from O3 and the queue); `Collections::SaveSmartPlaylist` via S7 |
| Play / Shuffle | all | detail buttons, menu | `Enter` / via menu | `Transport::PlaySource` from `tracks_page(Playlist / Liked / SmartPlaylist)` |
| Play next / Add to queue | all | menu | `Ctrl+Enter` / `Shift+Enter` | `Transport::InsertPlayNext` / `InsertIntoQueue` |
| Rename | custom | menu, title click | `F2` | `Collections::RenamePlaylist { id, name }` |
| Change cover / Remove cover | custom | menu | via menu | `Collections::SetPlaylistCover` / `RemovePlaylistCover` |
| Edit rules… | smart | menu, detail button | `Ctrl+E` | `Collections::SaveSmartPlaylist` |
| Export as M3U8 | all | menu | via menu | `Playlists::ExportPlaylistM3u8 { target }` |
| Export as ZIP | custom | menu | via menu | `Playlists::ExportPlaylistZip` |
| Delete (**danger**, Undo) | custom, smart | menu bottom | `Delete` | `Collections::DeletePlaylist` / `DeleteSmartPlaylist`; Undo **GAP-E4** (confirm dialog until it lands) |
| Reorder tracks | custom, Favorites | handle | `Alt+↑/↓` | `Collections::SetPlaylistOrder` / `SetLikedOrder` |

**Selection** (tracks, albums; a mixed selection is not allowed)

| Action | Shortcut | Notes |
|---|---|---|
| Play, Play next, Add to queue, Add to favorites, Add to playlist…, Edit tags… | as above | one command with all keys |
| Remove from library… (albums only) | `Shift+Delete` | confirm dialog lists the count. A selection has no "Go to…" |
| Select all / Clear selection | `Ctrl+A` / `Esc` | UI only |

**Player and output** (bar, full player, mini player, media keys)

| Action | Shortcut | Engine command |
|---|---|---|
| Play / pause | `Space` (tier 1), `Ctrl+Space` (tier 2, §9.1) | `Transport::TogglePlayPause` |
| Previous / Next | `←` `→` (tiered, §9.1), `Ctrl+←` `Ctrl+→` | `Transport::Previous` / `Next` |
| Seek −10 s / +10 s | `Shift+←` `Shift+→` | `Transport::SeekSeconds` (relative position computed in Dart from the snapshot) |
| Seek to a lyric line or a point on the bar | click | `Transport::SeekSeconds` |
| Shuffle / Repeat | `Ctrl+S` / `Ctrl+R` | `Transport::ToggleShuffle` / `CycleRepeat` |
| Volume ± / Mute | `↑` `↓` (tiered), `Ctrl+↑` `Ctrl+↓` / `M` | `Audio::SetVolume`, `ToggleMute` |
| Choose output / Refresh devices | chip → O4 | `Audio::SelectOutput`, `RefreshDevices` |
| Equalizer on/off, ReplayGain, Crossfade | O4, Settings | `Audio::SetEqEnabled`, `SetReplayGain`, `SetCrossfadeSeconds` |
| Reload lyrics / Search online | pane buttons | `Lyrics::ReloadCurrent` / **GAP-B2** |
| Toggle queue pane / lyrics pane / full player / mini player | `Q` / `L` / `F` / `Ctrl+M` | UI only (`WindowAction::ToggleMiniPlayer` for the window) |

**App**

| Action | Reachable from | Shortcut | Engine command |
|---|---|---|---|
| Add folders / files | title-bar menu, Library ⋮, empty states, Settings | via menu | `Library::ScanFolders`, `ScanFiles` |
| Drop files or folders | window | — | `Library::ImportPaths` |
| Rescan library / Cancel scan | menu, Settings | `F5` | `Library::Rescan`, `CancelScan` |
| Remove missing tracks | scan banner, Settings → Library | via banner | `Library::PruneMissing { roots }` |
| Focus search | anywhere | `Ctrl+F`, `/` | UI only |
| Go to destination 1–5 | rail, bar | `Ctrl+1` … `Ctrl+5`, `Ctrl+,` | UI only |
| Library tab 1–3 | tab bar | `Alt+1` `Alt+2` `Alt+3` | UI only |
| Shortcuts sheet | About, anywhere | `?` | UI only |
| Back (the one rule of §2.3) | back buttons | `Alt+←` | UI only |
| Quit | menu | `Ctrl+Q` | `Engine::Shutdown` |
| Backup export / import | Settings → Backup and restore, Playlists ⋮ | via menu | `Playlists::ExportCollectionsZip`, `ImportCollectionsZip`, `ImportPlaylistM3u`; the ZIP kind is read first (**GAP-B5**, §6.2 group 9) |
| Import from Spotify or YouTube Music link | Playlists ⋮ | via menu | **GAP-B4** |
| History import / export / clear | Settings, Stats ⋮ | via menu | `History::ImportListens`, `ExportListens`, `ClearListens` |
| Batch lyrics | Settings → Online sources | via menu | `Lyrics::StartBatch`, `CancelBatch` |
| Album-scoped ReplayGain scan (a Compose menu item) | album ⋮ | via menu | **GAP-E7** (only the library-wide `Library::ScanReplayGain` exists) |

### 7.2 What the catalogue changes against iced 1.0.0

- Delete album moves out of the play group into its own danger section (audit I-L2).
- Add to playlist is one picker with toggle semantics and an announcement (audit I-P3).
- Track rows gain a (+) button, so adding a track to a playlist is 2 steps from the row (§5.1, T3b).
- Remove from queue, clear and reorder are new for the desktop queue and carry Undo.

---

## 8. States catalogue

Plan principle 6: every screen specifies loading, empty, error and partial states. R-18: a state not listed here is not
invented in code; ask. State widgets are one set of parts: an icon in a tonal surface, a title, one sentence, at most
one `FilledButton` (the call to action) and one `TextButton` (secondary).

### 8.1 Per screen

"—" means the state cannot occur. "Offline" only exists where a screen calls an online provider; local playback and
the library never depend on the network.

| Screen | Loading | Empty | Error | Partial | Offline |
|---|---|---|---|---|---|
| **S2 Library**, Albums / Artists / Tracks | cached rows at once; nothing while the first page arrives (no skeleton, principle 8) | *Library is empty*: "Add music" + the folder picker; Artists identical (UX-D26) | read failure: "Can't read your library" + "Try again" (`TextButton`) and the file path in a copyable detail | scan banner (§8.4): rows appear as the engine reports `Library::Changed`; "N tracks missing" banner | — |
| **S2 filtered** | — | *No matches*: "No albums match these filters" + "Clear filters" | — | — | — |
| **S3 Album detail** | cached | "This album has no tracks" (race with a rescan) + "Back to Albums" | "This album is not in your library any more" + back | per-row "File not found" (disabled row, tooltip with the path) | cover fetch: "Can't reach the cover services" |
| **S4 Artist detail** | cached | "No albums" | not found + back | picture missing → letter tile | picture fetch: same as above |
| **S5 Playlists** | cached | no custom list: Favorites row + "Create your first playlist" (`FilledButton`); no smart: row text only | `collections()` failed: "Can't load your playlists" + "Try again" | import running: row "Importing {name}…" with progress | — |
| **S6 Playlist detail** | cached | "This playlist is empty" + "Add songs" (opens Library) | not found + back | "{count, plural, one {1 track could not be matched} other {# tracks could not be matched}}" after an import, with a list (`Playlists::Import…` result) | — |
| **S7 Smart editor** | live count "Counting…" | "0 tracks match" in the tertiary role | rule error under its field | — | — |
| **S8 Search** | typing: keep the previous results until the new page arrives (no spinner); a `LinearProgressIndicator` after 300 ms | idle: recent searches or "Search your library"; no hits: "Nothing matches “{query}”" + "Try fewer words" | "Search failed" + "Try again" | `truncated`: "Showing the first {count}. Refine your search." | YTM group (P10): "Can't reach YouTube Music" |
| **S9 Up next** | `LinearProgressIndicator` while a queue page loads | "Nothing in the queue" + "Play something from your library" (opens Library) | "Can't load the queue" + "Try again" | a row whose file is missing is struck through and skipped on play | — |
| **S10 Lyrics** | "Loading lyrics" (small progress) | "No lyrics for this track" + "Search online" | "Can't read the lyrics file" | unsynced lyrics shown as text with "Not synced" label | "Can't reach the lyrics providers" |
| **S11 Full player** / **S12 mini** | — (the bar shows the loaded track at once) | nothing loaded: bar shows "Nothing playing" with cover placeholder; mini player hidden | playback failed: bar shows "Can't play this file" + "Skip" (the engine advances after a failure) | buffering: `CircularProgressIndicator` on the play button | — |
| **O4 Audio panel** | devices refreshing: progress in the list header | "No other outputs found" + "Refresh" | direct open failed: row error "Couldn't open {device}" (device stays selected as shared) | — | — |
| **Output device lost** (S1 chip, O4; mid-playback) | — | — | the selected device disappears from `Event::Audio::DevicesUpdated`, or playback stops with an `Engine::Notice` of kind `Error`: the chip turns outlined "Output not found", playback shows paused, and a snackbar says "{device} is not available. Choose another output." with the action "Choose output" (opens O4). The selection is **not** silently changed; the user picks. The engine has no coded event for this: **GAP-E9** | — | — |
| **S13 Settings** | — | search with no hit: "No settings match “{query}”" | save failed: snackbar "Couldn't save settings" + "Retry" | dependent rows disabled with a reason | provider rows: key state "Needs a key" |
| **S14 Stats** | "Calculating…" for a big history (progress, not a spinner page) | *No listens yet* + explanation of when a listen counts ("half its length or 4 minutes") + "Import history…" | "Can't read your history" | import running: banner "Importing {file}…" | — |
| **S14 Stats, history off** | — | *Listening history is off*: "Turn it on to see your stats" + `FilledButton` "Turn on listening history" (writes `ListeningStats`) | — | existing data stays visible read-only above the notice | — |
| **S15 Recap** | "Preparing your recap" until `RecapReady` | "Not enough listening yet" | "Couldn't build the recap" | — | — |
| **O5 Tag editor** | — | — | per-field error; "{count} files could not be written" list from `Tags::Saved { failed }` | partial write: "Saved 3 of 5 files" | cover/lyrics fetch: "Can't reach the providers" |
| **O6 Lyrics batch** | running: progress + log | "Choose at least one folder" | per-track outcome list | summary (`LyricsBatchSummary`) | all providers unreachable: summary says so |
| **S16 Onboarding** | scanning: progress | the screen itself | permission denied (Android): "Azurose can't read your music" + "Open settings" | — | — |

### 8.2 Rules for every state

1. **No skeleton shimmer, no full-page spinner.** Cached data shows at once; an unavoidable wait is a thin
   `LinearProgressIndicator` at the top of the region (shown after 300 ms) or `CircularProgressIndicator` on the
   control that waits.
2. **An error says what happened, then what the user can do**, in two short sentences at most (§10), and offers a
   retry when a retry can help. Technical detail goes behind a "Copy details" `TextButton`.
3. **Partial beats blocking.** A scan, import or fetch never blocks the screen; progress shows in a banner or inline.
4. **Disabled controls say why** in their tooltip or subtitle.
5. **A destination never disappears.** A feature that is off shows an explanation and the control to turn it on.

### 8.3 Confirm dialogs: the complete list

Principle 7: only irreversible actions confirm. Everything else acts and offers Undo (§10.4).

| Dialog | Trigger | Why it confirms | Wording keys |
|---|---|---|---|
| Remove from library | Album menu, selection | The engine purges the album entry and its cached covers and has no restore command (`delete_albums`); the only way back is a rescan, which is slow on a large library and not instant like an Undo. Audio files are **not** touched | title "Remove {count, plural, one {this album} other {# albums}} from your library?"; body "Your music files stay where they are. If the folder is still in your library, a rescan adds them back."; actions "Cancel", "Remove" |
| Clear listening history | Settings, Stats ⋮ | Irreversible data loss | two-step as today: body "This deletes all {count} listens. Export first if you want a copy."; "Cancel", "Delete history" |
| Replace on import | Full-backup ZIP "Replace" (never offered for a single-playlist ZIP, §6.2 group 9) | `replace: true` replaces **all** collections (favorites, playlists, smart playlists) with the backup's | "Replace your favorites and playlists with the backup?"; "Cancel", "Replace" |
| Remove missing tracks | scan banner | Prunes entries (§4.11) | see §4.11 |
| Discard changes | Tag editor | Unsaved edits | "Discard your changes?"; "Keep editing", "Discard" |
| Delete playlist | custom, smart | **Undo instead** once **GAP-E4** lands; until then a confirm "Delete “{name}”?" with "Cancel", "Delete" | |

### 8.4 Global and banner states

- **Scan banner (O13).** Shown while `Event::Library::ScanProgress` arrives: "Scanning {phase} · {scanned} of {total}"
  with a `LinearProgressIndicator` and a "Cancel" `TextButton` (`Library::CancelScan`). When `ScanFinished { cancelled
  }` arrives it turns into "Library up to date · {count} tracks" (or "Scan cancelled") for 5 seconds. The player bar
  never shows scan state.
- **Restored from backup.** `LibraryMeta.restored_from_backup` shows a one-time dialog: "Your library file was damaged,
  so Azurose restored the last good copy. Rescan to pick up recent changes." with "Rescan" and "Dismiss".
- **Engine notice stream.** `Event::Engine::Notice` is shown per §10.4. **Resync required** (`EventStreamError::
  ResyncRequired`) is silent: the projection store re-attaches and rebuilds; nothing is shown unless it fails twice
  ("Lost connection to the audio engine" + "Restart Azurose").
- **Permission lost** (Android, iOS): a persistent banner on Library "Azurose lost access to your music" + "Fix".

---

## 9. Keyboard map

100 % of the action catalogue (§7) is reachable by keyboard on desktop: every action is in the context menu, which opens
with `Menu` or `Shift+F10` on the focused item, and the common ones also have a direct key. WP5.9 implements this
table through `Shortcuts` / `Actions` (a planned folder, plan §3.8); the `?` sheet (O10) is generated from the same
definitions, so there is one list (UX-D29).

### 9.1 How conflicts are resolved (UX-D32, answers Q-N6)

1. **The focused widget wins.** A text field consumes editing keys and printable characters; a list or grid consumes
   arrows, `Home`, `End`, `PageUp`, `PageDown`, `Enter`, `Space` and `Ctrl+A`; a `Slider` consumes arrows; menus and tab
   bars consume arrows. A global shortcut fires only for a key the focused widget did not consume.
2. **Two tiers for the keys that clash.** The plain keys of iced 1.0.0 are kept as **tier 1**; they work when focus is on
   the shell (rail, player bar, empty page area, full player). (Coordinator decision 2026-12-13, made after G2; the owner may revise it: "shell"
   means no focused interactive widget; a focused rail or player-bar button also disables tier 1, use the tier-2 chord
   there.) The same actions have **tier 2** chords that no list or field consumes, so transport works from anywhere
   except inside a text field:

   | Action | Tier 1 (plain, iced) | Tier 2 (always) |
   |---|---|---|
   | Play / pause | `Space` | `Ctrl+Space`, media key (`Space` is consumed by lists; `Ctrl+Space` is bound to nothing else in §9) |
   | Previous / next track | `←` / `→` | `Ctrl+←` / `Ctrl+→`, media keys |
   | Seek −10 s / +10 s | `Shift+←` / `Shift+→` | `Ctrl+Shift+←` / `Ctrl+Shift+→` |
   | Volume up / down | `↑` / `↓`, `K` / `J` | `Ctrl+↑` / `Ctrl+↓` |

3. **Single letters** (`F`, `Q`, `L`, `M`, `?`, `/`) are tier 1 and never fire while a text field has focus.
4. **`Esc` closes one transient layer** and never navigates (§2.3). **`Alt+←`** is back, by the one rule of §2.3 (pops a detail, else goes to Library, then nothing on desktop).

### 9.2 Global

| Key | Action | Notes |
|---|---|---|
| `Ctrl+1` … `Ctrl+5` | Library, Playlists, Search, Stats, Settings | `Ctrl+,` also Settings |
| `Alt+1` `Alt+2` `Alt+3` | Library tab: Albums, Artists, Tracks | only on Library |
| `Ctrl+F`, `/` | Focus search | opens Search; `/` is tier 1 |
| `F6` / `Shift+F6` | Move focus to the next / previous region: title bar, rail, content, pane, player bar | |
| `Tab` / `Shift+Tab` | Next / previous focusable control inside a region | visible focus ring from the state layer |
| `Q`, `L` | Toggle the Up next / Lyrics pane (or the matching full-player tab) | |
| `F` | Toggle the full player | |
| `Ctrl+M` | Toggle the mini-player window | |
| `F5` | Rescan the library | |
| `?` | Keyboard shortcuts sheet | |
| `Ctrl+Q` | Quit | |
| `Alt+←` | Back (§2.3) | |
| `Ctrl+Space` | Play / pause | tier 2 of `Space`; works from lists (§9.1) |
| `Ctrl+Z` | Undo the last undoable edit | only while its snackbar is showing |
| `Esc` | Close the top-most transient layer | |

### 9.3 Lists, grids, selection and search

| Key | Where | Action |
|---|---|---|
| `↑` `↓` / `←` `→` | list / grid | Move focus (grids move in two dimensions) |
| `Home` `End` `PageUp` `PageDown` | list / grid | Jump |
| `Enter` | row, card, search hit | Play (every item type) |
| `Alt+Enter` | album, artist or playlist card or row | Open its detail page (same as a click) |
| `Shift+Enter` | row, card, search hit | Add to queue |
| `Ctrl+Enter` | row, card, search hit | Play next |
| `Space` | list / grid | Toggle selection of the focused item (the first press starts selection mode) |
| `Shift+↑/↓` | list / grid | Extend selection |
| `Ctrl+A` | list / grid | Select all shown |
| `Menu`, `Shift+F10` | focused item | Open the context menu |
| `Ctrl+L` | focused or selected item; the current track when no item is focused | Add to / remove from favorites |
| `Ctrl+P` | same | Add to playlist… picker |
| `Ctrl+E` | same | Edit tags / edit rules |
| `Delete` | queue row, playlist row, playlist | Remove from queue / playlist (Undo); delete the playlist (Undo once GAP-E4 lands, a confirm dialog until then) |
| `Ctrl+Z` | while an Undo snackbar is showing, or in the queue pane / a playlist after an edit | Same as the snackbar's Undo |
| `Shift+Delete` | album | Remove from library… (confirm) |
| `Alt+↑` / `Alt+↓` | queue row, playlist row | Move the item up / down |
| `F2` | playlist | Rename |
| `↓` | search field | Move into the results |
| `↑` | first search row | Back to the field |
| `Enter` in the field | search | Activate the top hit |
| `Esc` | search field | Clear, then leave the field |

### 9.4 Dialogs, menus, pickers

`Enter` activates the default button, `Esc` cancels, `Tab` cycles inside the dialog (focus is trapped and returns to the
trigger on close), arrows move in menus and `Right` / `Left` open and close submenus, type-ahead is not required.
The settings search field takes focus when Settings opens on a wide window.

### 9.5 What changes against iced 1.0.0

| Binding | iced 1.0.0 | This spec |
|---|---|---|
| `Space`, `←` `→`, `Shift+←/→`, `↑` `↓`, `J` `K`, `M`, `Ctrl+S`, `Ctrl+R`, `Ctrl+M`, `F`, `F5`, `Ctrl+Q`, `?`, `Ctrl+F`, `/` | as listed | **Kept**; the plain arrows and `Space` become tier 1 (§9.1) |
| `Esc` | closes one layer, else goes to the previous page | closes one layer only; `Alt+←` is back (§2.3) |
| `T` (toggle lyrics/queue panel in video mode) | yes | YTM video, specified in P10 |
| `Ctrl+Space`, `Q`, `L`, `Ctrl+1…5`, `Alt+1…3`, `F6`, `Enter` / `Shift+Enter` / `Ctrl+Enter`, `Ctrl+L/P/E`, `Alt+↑/↓`, `Delete`, `F2`, `Menu` | none | **New** |

---

## 10. UX copy rules

All user-facing text lives in the planned ARB file (plan §3.8 Dart rule 5). English only for now, written so another
language can follow.

### 10.1 Voice

- **US English spelling** in every string (color, minimize, optimization, licenses, favorites), as the iced UI uses.
- **Sentence case** for every label, title, button, menu entry and heading ("Add to queue", not "Add To Queue"). Proper
  nouns keep their capitals (Azurose, ReplayGain, Discord, MusicBrainz, FLAC).
- **Buttons are verbs** naming the result: "Add to queue", "Save as playlist", "Remove", "Scan now". Never "OK",
  "Yes", "Submit". A dialog's two buttons are the action and "Cancel".
- **Plain and short.** One idea per sentence, no marketing, no "please", no exclamation marks, no emoji. Prefer "can't"
  over "unable to". Describe what happens, not how the program works ("Your music files stay where they are").
- **Titles and labels have no final full stop;** body text and subtitles that are sentences do.
- **Errors:** what happened, then what to do, in at most two sentences ("Can't read your library. Try again."). Never
  show a raw error string, an exception name or a path as the message; put them behind "Copy details".
- **Numbers, dates, durations, units** come from `intl` formatting. Units: "kHz", "bit", "kbps", "dB", "s".
  "24-bit / 96 kHz" in prose. The engine's quality string (`FLAC / 24BIT / 96KHZ`, `AlbumSummary.quality`) is a data
  label shown **verbatim** on album cards and album headers. Per-track and current-stream specs are not that string: the
  Tracks Quality column ("FLAC 24/96") and the full player's spec chip ("FLAC · 44.1 kHz · 16-bit · 124 kbps") are
  formatted by the UI from the structured fields (`codec`, `bits_per_sample`, `sample_rate`, and `bitrate_kbps` from
  `StreamInfo` for the playing stream) with `intl`.

### 10.2 ARB mechanics

1. **No concatenation, ever.** A sentence with a variable is one ARB message with placeholders, so word order can
   change per language.
2. **Plurals and gender use ICU**: `{count, plural, one {1 track} other {# tracks}}`. Select (`{platform, select, …}`) is
   used where the wording differs by platform (for example "Allow access to your music").
3. **Keys** are `<feature>_<screen>_<element>` in `snake_case` (`library_albums_empty_title`); shared nouns live in
   `common_*` (`common_cancel`, `common_remove`). Every message has a `description` for translators. Strings that are
   reused across surfaces are defined once.
4. **Shortcuts are not part of a string.** Tooltips are a message ("Play next") plus a separately formatted shortcut
   from the shortcut definition, so the sheet and the tooltips never disagree.
5. **No hard-coded provider or file-format names** in sentences except through placeholders.

### 10.3 Vocabulary (one word for one thing)

| Use | Not |
|---|---|
| Library | Collection, catalog |
| Playlist, smart playlist, **Favorites** (the heart collection) | "Liked songs" |
| Add to favorites / Remove from favorites (heart tooltip and menu); the filter chip is "Favorites" | Like, Love |
| Play next · Add to queue · Up next · Queue | Enqueue, Hand line |
| Output, output device; **Bit-perfect**, **Shared output**, **Direct** | Sink, exclusive mode |
| Remove from library (files stay) · Delete playlist · Delete history | Purge, wipe |
| Album, artist, track (UI nouns); "song" is not used | Song, release |
| Scan, rescan | Index, sync |
| Equalizer (page and switch), profile, band | EQ preset (not a PEQ term) |

**Vietnamese glossary (WP5.17, `app_vi.arb`):**

| Use | Vietnamese | Not |
|---|---|---|
| Library | Thư viện | Bộ sưu tập, danh mục |
| Playlist / smart playlist | Danh sách phát / danh sách phát thông minh | Playlist (in prose) |
| Favorites / Add to favorites | Yêu thích / Thêm vào yêu thích | Bài hát đã thích, Like |
| Play next · Add to queue · Up next · Queue | Phát tiếp theo · Thêm vào hàng đợi · Tiếp theo · Hàng đợi | Xếp hàng, hàng chờ |
| Output / output device | Đầu ra / thiết bị đầu ra | Ngõ ra, cổng ra |
| Bit-perfect / Direct / Shared output | Bit-perfect (keep) / Trực tiếp / Đầu ra chia sẻ | Hoàn hảo bit, độc quyền |
| Album · artist · track | Album · nghệ sĩ · bài hát | Ca khúc, bản nhạc |
| Scan / rescan | Quét / quét lại | Lập chỉ mục, đồng bộ |
| Equalizer / profile / band | Bộ cân bằng / cấu hình / dải | EQ preset, hồ sơ, băng tần |
| Preamp / gain / Q / frequency | Tiền khuếch đại / độ tăng / Q / tần số | — |
| Low shelf · high shelf · low pass · high pass | Nâng dải tần thấp · cao · Cắt dải tần thấp · cao | — |
| ReplayGain · Crossfade · FLAC · DSD · ALSA · PipeWire · MPRIS · Discord RPC | keep as-is | — |
| Listening history / recap | Lịch sử nghe / tổng kết | Lịch sử phát |
| Play (count) / listen (history entry) | Lượt phát / lượt nghe | — |
| Streak | Chuỗi (ngày liên tiếp) | — |
| Lyrics / synced / plain text | Lời bài hát / đồng bộ / văn bản thuần | Ca từ |
| Tags / cover / tray / seek / undo | Thẻ / ảnh bìa / khay hệ thống / tua / hoàn tác | Nhãn |
| Remove from library / delete playlist | Xóa khỏi thư viện / xóa danh sách phát | Gỡ bỏ, thanh lọc |
| System (locale/theme) | Hệ thống | Máy |

### 10.4 Snackbars, Undo and notices (UX-D33)

1. **Who speaks.** The UI owns the confirmation of every action the user took (so it can carry **Undo**). The engine's
   `Event::Engine::Notice { kind, text }` is for what the user did not just do: scan results, background fetches, file
   open from outside, failures. Until notices carry a code and parameters (**GAP-E6**: today the text is an English
   `format!` string, for example "Plays next · {title}"), the UI **drops `Success` and `Info` notices that follow a user
   action**, and shows `Warn` and `Error` as received. With coded notices every message is an ARB string.
2. **One snackbar at a time**, queued, 4 s; with an action 6 s. Pausing on hover or focus on desktop. Position: above the
   player bar or mini player, never over it. Errors do not auto-dismiss while the window is unfocused.
3. **Undo is the action button**, labelled "Undo", and it is the only action. It restores the state before the action
   and is valid until the snackbar closes or the next edit of the same list.
4. **Announcements.** Every snackbar and toggle result is a polite `Semantics` live region.

| Action | Snackbar text (ARB with placeholders) | Undo |
|---|---|---|
| Add to queue | "{count, plural, one {Added to queue} other {# tracks added to queue}}" | removes them |
| Play next | "{count, plural, one {Plays next} other {# tracks play next}}" | removes them |
| Remove from queue | "Removed “{title}” from the queue" | restore (GAP-E4) |
| Clear play next / queue | "Cleared the queue" | restore (GAP-E4) |
| Move in queue | none (the row moves) | `Ctrl+Z` right after the move, or the toast-less undo (GAP-E4) |
| Remove from playlist | "Removed from “{name}”" | `AddTracksToPlaylist` + `SetPlaylistOrder` |
| Delete playlist | "Deleted “{name}”" | restore (GAP-E4) |
| Add to playlist | "Added to “{name}”" | removes |
| Add to / remove from favorites | none (the heart toggles) | — |
| Saved queue as playlist | "Saved “{name}”" with an "Open" action | — |

### 10.5 Settings copy

Every setting has a **label** (what it is) and a **subtitle** (one sentence: what it changes). Labels are nouns or
short noun phrases ("Crossfade"), switches read as the thing that is on ("Watch folders for changes"). Disabled rows
give the reason as the subtitle. Words like "enable" and "toggle" are not used.

---

## 11. Disposition of the §3.7 proposals

**Accepted** = built as written. **Modified** = built with the change named. **Rejected** = not built; the reason is
given. "G2" proposals are the ones plan §3.7 marks "the owner approves at G2".

| # | §3.7 proposal | Disposition | What and why |
|---|---|---|---|
| 1 | Unified IA, five destinations, same order everywhere | **Modified** | Same five destinations. Stats is **always present** and explains itself when listening history is off (§3.7 hid it); Search is a destination *and* a title-bar field on desktop (UX-D1, UX-D9) |
| 2 | Stats shown "only when listening stats are on" (IA table) | **Rejected** | A destination that appears and disappears with a setting caused audit A-N1 and I-T3. Replaced by the "history off" state (§8.1) |
| 3 | Rail on Expanded, standard `NavigationDrawer` on Large | **Modified** | Large uses `NavigationRail(extended: true)`, the same official widget, so the logic is shared (UX-D2) |
| 4 | List-detail in Library on Expanded (§3.6 table) | **Modified** | List-detail only for Artists and Playlists and only when the content area is ≥ 720 dp; Albums open a full-width page because a grid needs the width (UX-D30) |
| 5 | Settings map: 11 groups | **Accepted** | With Equalizer as its own page, About holding the shortcuts sheet, YTM rows hidden until P10, UI-state keys excluded (§6) |
| 6 | "One ordered list per kind" for providers | **Modified** | Fixed priority order with a `Switch` each; reordering would need a new stored key (UX-D28) |
| 7 | "Diagnostics and logs" in Advanced | **Rejected for 2.0.0** | Neither app has them; not iced parity. Can be added in a later release (UX-D22) |
| 8 | Settings search field | **Accepted** | Finds the real control, not a link; focused on open on wide windows (UX-D34) |
| 9 | Capability-driven hiding | **Accepted** | §6.3 |
| 10 | Desktop player bar with output / bit-perfect chip, Queue and Lyrics toggles | **Accepted** | UX-D5, UX-D6 |
| 11 | Supporting pane "Up next \| Lyrics" | **Accepted** | 360 dp, Expanded and Large; Compact and Medium use full-player tabs (UX-D5) |
| 12 | Full player with lyrics beside; Compact tabs "Up next \| Lyrics \| Audio" | **Modified** | Wide: content-area layer that keeps the rail (UX-D7). Compact: four tabs, adding **Playing** (UX-D21) |
| 13 | Two-section queue (O-15) with "Add to queue" defaulting to the user section | **Accepted** | Verified in the engine (UX-D18) |
| 14 | Queue: drag reorder, multi-select remove, Clear with Undo, Save as playlist | **Accepted** | Reorder inside a section only (engine); Undo needs GAP-E4 (UX-D15, D19, D20) |
| 15 | Global search: groups, type-ahead, `Enter`, `Shift+Enter`, recents | **Accepted, modified** | Dense rows, top-hit `Enter`, `Ctrl+Enter` play next, diacritic and word matching (UX-D16, D17, D35) |
| 16 | In-view filter, sort and view mode in the same place | **Accepted** | Toolbar of §4.2 |
| 17 | Filter chips: Liked (shown as Favorites), Hi-res, Lossless, DSD, Recently added | **Accepted** | Defined in §5.5; the chip is named "Favorites" (UX-D10, UX-D40) |
| 18 | First run per platform, scan banner, empty library state | **Accepted** | §4.10, §8.4 (UX-D26) |
| 19 | Multi-select on desktop with an action bar (Play, Queue, Add to playlist, Edit tags) | **Accepted, extended** | Also long-press selection on Compact, which Compose had only for delete (UX-D11) |
| 20 | Drag and drop onto playlists and the queue pane | **Accepted** | With spring-loaded navigation (UX-D27) |
| 21 | Motion respects `enable_animations` and system reduce-motion | **Accepted** | §6.2 Appearance |
| 22 | Prefer undo to confirm | **Accepted** | Remove from library confirms, and that is **not an exception**: principle 7 itself lists deleting albums as an irreversible action (UX-D13). The one temporary exception is a playlist delete, which confirms until GAP-E4 |
| 23 | Keyboard complete on desktop | **Accepted** | §9 (UX-D32) |
| 24 | YTM as a source: Local / YTM filter, YTM search group | **Accepted** | Slots reserved and hidden (§2.6) |
| 25 | Principle 8: optimistic transport, no skeleton shimmer, search < 50 ms | **Accepted** | §8.2; the bridge reconciles with events |
| 26 | *(not in §3.7)* Desktop minimum window 480×560 dp instead of iced's 900×700 | **Beyond parity, for the owner's approval at G2** | UX-D3: lets a narrowed window drop into Compact. If rejected, the window keeps a larger minimum and Compact on desktop is reachable only on mobile |

---

## 12. Audit question map (Q-IDs)

Every open question of `docs/UX_AUDIT.md` §8 is answered by a decision or kept open. Already decided before this spec:
`Volume` and `YtmVideoPanelHidden` are UI state; YTM settings live in Online sources (hidden until P10); `DiscordClientId`
is file-only; light-first; desktop-first unified IA; official Material only.

| Q | Resolved by | | Q | Resolved by |
|---|---|---|---|---|
| Q-N1 | UX-D31 | | Q-S6 | UX-D2, UX-D24 (§6.7) |
| Q-N2 | UX-D9 | | Q-S7 | UX-D42 |
| Q-N3 | UX-D4 | | Q-S8 | UX-D14 |
| Q-N4 | UX-D1 | | Q-S9 | UX-D22 |
| Q-N5 | UX-D7, UX-D8 | | Q-S10 | UX-D22 |
| Q-N6 | UX-D32 | | Q-S11 | UX-D29 |
| Q-Q1 | UX-D18 | | Q-F1 | UX-D17 |
| Q-Q2 | UX-D19 | | Q-F2 | UX-D16 |
| Q-Q3 | UX-D20 | | Q-F3 | UX-D10 |
| Q-Q4 | UX-D6, UX-D8 | | Q-F4 | UX-D12 |
| Q-Q5 | UX-D6 | | Q-F5 | UX-D35 |
| Q-Q6 | UX-D18 (`Alt+↑/↓`) | | **Q-D3** | Decided: keep splitting (§13) |
| Q-S1 | UX-D23 | | Q-X1 | UX-D15 |
| Q-S2 | decided: UI state (§6.6) | | Q-X2 | UX-D11 |
| Q-S3 | decided: Online sources, hidden until P10 (§6.4) | | Q-X3 | UX-D26 |
| Q-S4 | UX-D41 | | Q-X4 | UX-D13 |
| Q-S5 | decided: file-only (§6.2, group 7) | | Q-X5 | UX-D37 |
| | | | Q-X6 | UX-D36 |

---

## 13. Owner decisions at G2

### Q-D3: how to group artists whose name contains `&` (core data decision, **decided at G2**)

**Owner decision (2026-12-13):** keep splitting: `A & B` stays two artists, as core does today. No user-editable
exception list is scheduled; the options below are kept for the record.

Today core splits `Cinder & Salt` into two artists (`split_artists`, a separator regex and an exception list in
`azurose-core`), so a band named `A & B` is shown as two artists in Library and Stats (audit I-F5, X-7). This spec does
not design around a change: the Artists tab, the Stats artist rows and artist search show the engine's grouping as it is.

| Option | Behaviour | Cost |
|---|---|---|
| **A. Keep splitting, add a user-editable exception list** (coordinator's recommendation, 2026-12-13) | Collaborations still split; the owner lists names that must stay whole ("Cinder & Salt") | New stored list; a small Settings → Library row "Artist names that are not split"; core change |
| B. Stop splitting entirely | Every artist string is one artist | Collaborations ("Aster & Quill") become their own artists; large behaviour change |
| C. Use the album-artist tag first, split only when it is missing | Albums by a band keep their name; singles by collaborators still split | Depends on tag quality; two code paths |
| D. Aliases and merge UI | The user merges or splits any artist by hand | Largest; needs new data and a new screen |

**Recommendation: A**, because it keeps today's behaviour for everyone who relies on it, fixes the named bug, and needs
one new row. Nothing in P4 or P5 depends on it; if A is chosen, the row is added to the Library group (§6.2) in a
later WP and the Artists wireframe does not change.

### Expanded T4c with the pane closed (clear the queue): option (1) approved at G2

Three steps (`Q`, ⋮, "Clear queue") against iced's two, because the queue is a pane that must be open first (§5.1). With
the pane open it is two. Options: **(1)** accept (recommended: undoable, keeps playing, one key from the pane); **(2)** add a
direct "Clear queue" to the player bar's ⋮ menu, which makes it 2 steps with the pane closed but puts a second home
for the action next to the queue's own menu. The spec builds (1). It depends on GAP-E3 either way.

### Compact T6 (settings by name): option (1) approved at G2

An acceptance target that is one step worse than its (inferred) baseline when a scroll is not counted as a step
(§5.1): 3 steps through short group pages against Compose's 2 steps plus a scroll through one long page. Options: **(1)**
accept it (recommended: it removes the scroll and the long page the owner named as a pain point); **(2)** open Settings on
the last used group, which makes a repeat visit 2 steps but hides the group list one step away; **(3)** autofocus the
settings search on Compact, which makes it 2 steps plus typing but opens the keyboard over the page. The spec builds (1).

---

## 14. Decisions (approved at G2)

Made by the author under the coordinator's delegation, preferring fewer steps and official components. Approving this
spec at G2 approves them; any can be reversed by editing the cited section.

| ID | Decision | Alternatives rejected | Why |
|---|---|---|---|
| UX-D1 | **Stats is always a destination**; when listening history is off it shows an explanation and a button to turn it on | Hide it when off (§3.7 draft, iced) | Destinations must not change with a toggle (A-N1, I-T3) |
| UX-D2 | **Large = `NavigationRail(extended: true)`**, collapsible; `SidebarVisible` (unused key) stores it | Permanent `NavigationDrawer` | One official widget for Medium to Large; the key already exists |
| UX-D3 | Desktop minimum window **480×560 dp** (**beyond iced parity**; §11 row 26 asks the owner to approve it) | Keep the iced 900×700 | A narrow window should drop into Compact, not refuse to shrink |
| UX-D4 | **One back rule** (§2.3): close the top layer, else pop a detail route, else from a non-Library destination go to Library, else exit on Android (nothing on desktop). `Alt+←`, the mouse back button and Android back all follow it; `Esc` only closes layers. Closes Q-N3 | Desktop `Alt+←` as browser-style history (previous destination); Android always straight to Library | One rule for every platform (A-N3); no second rule for desktop |
| UX-D5 | Persistent now-playing layer: bar + 360 dp supporting pane on wide, mini player + full-player tabs on Compact and Medium | Pane on Medium; popup queue | Matches §3.6 classes; one queue UI |
| UX-D6 | **Output chip** on the bar (and in the full player); its popup (Audio panel) holds output, EQ switch, ReplayGain, crossfade, writing the same settings as Settings. Compact mini player appends "· Bit-perfect" for `Perfect` and "· Direct" for `Direct`; `NotPerfect` reads "Not bit-perfect" until the engine reports a reason (GAP-E8). The panel is a `Dialog` (bottom sheet on Compact), not a menu | Player-only controls (iced); Settings-only | T5 = 2 steps and settings stay findable |
| UX-D7 | **Full player is a content-area layer** that keeps rail and title bar and replaces the player bar | Full-window replacement (iced); a side sheet | Navigation always visible (I-N5), transport stays in reach |
| UX-D8 | Mini-player window stays parity (no queue, no lyrics) | Add queue and lyrics | Not iced parity; the pane covers it |
| UX-D9 | Search is a destination **and** a title-bar field on wide desktop; autofocus on Compact | Field only; page only | Both entry points exist today; the rail item must highlight (I-N2) |
| UX-D10 | Filter field + chips (Favorites, Hi-res, Lossless, DSD, Recently added) with the definitions of §5.5; AND; per tab | No chips; OR semantics | §3.7 proposal; AND narrows; per-tab fields differ |
| UX-D11 | Multi-select: desktop (hover checkbox, `Ctrl`/`Shift`-click) and Compact (long-press) for tracks and albums, with a selection bar | Desktop only; albums only | T3c; Compose already selects on long-press |
| UX-D12 | Tracks columns: cover, Title/Artist, Album, Quality, Duration; sort by the sort menu only | Sortable column headers | `LibrarySort` has no Album/Quality variant; keeps the engine unchanged |
| UX-D13 | **Remove from library** sits in a separate danger group and **confirms**, with copy that files are not deleted | Undo; keep it among the play actions (iced) | Undo would need a restore command the engine lacks; the way back is a rescan, which is not instant (I-L2, X-12) |
| UX-D14 | **One** import entry for playlist files and backups; the ZIP is inspected first and the dialog follows its kind (single playlist: no choice; full backup: Merge by default, Replace with a confirm; GAP-B5). Backup, history tools and audio options are home in Settings, with entry points on Playlists ⋮ and Stats ⋮ | Keep the Playlists backup card; two import buttons | I-S9, I-P1, X-6 |
| UX-D15 | **Undo** for: remove from queue, clear, queue reorder, remove from playlist, delete playlist (and smart playlist), add to queue / playlist. Implemented per §10.4; the restore needs **GAP-E4** | Confirm dialogs for these; Undo for everything | Principle 7; X-1 |
| UX-D16 | Search results are **dense rows** in groups with a cap and "Show all" | Cover cards (iced) | I-F6 |
| UX-D17 | Search matches words (AND), case and diacritics, over the fields listed in §4.5 | Substring only; fuzzy | I-F2; fuzzy risks noise and cost. Needs **GAP-C1** |
| UX-D18 | Queue: Now playing, **Play next** (user), **Next from {source}**; "Add to queue" appends to the user section (verified in the engine); `Alt+↑/↓` reorders inside a section | Append to the source tail; cross-section drag | Matches O-15; the engine forbids cross-section moves |
| UX-D19 | **Clear queue keeps the current track playing**; "Clear play next" is separate. Until GAP-E3, any entry whose scope would stop the current track is hidden | Clear stops playback (engine today) | Surprise-free; needs **GAP-E3** |
| UX-D20 | **Save queue as playlist** is in 2.0.0, default name "Queue · {date}" | Defer to 2.x | §3.7 and Appendix B list it; one existing command |
| UX-D21 | Compact full player has **four tabs**: Playing, Up next, Lyrics, Audio, with a transport strip on the last three | Three tabs of §3.7 | One `TabBarView`; the cover page is the Compose "Cover" tab |
| UX-D22 | No restart action and no diagnostics/logs in 2.0.0; restart-bound settings say "Applies after restart" | Add a restart button; add a log viewer | Not parity; both can come later |
| UX-D23 | **Equalizer** is its own settings page; the player has only a switch | EQ inside Playback | §3.7 map; many controls |
| UX-D24 | **No graphic EQ** in 2.0.0; `EqPreset`/`EqGains` stay sanitised in the file with no UI; Android PEQ keys stay dropped (ADR 0001 C1) | Keep a 10-band graphic EQ with its own switch | Plan WP2.4 left this to this spec; PEQ supersedes it and Compose's graphic keys are unused |
| UX-D25 | **One time control** in Stats: rolling ranges plus a picker that shows one named chip | Three independent controls (iced) | I-T1 |
| UX-D26 | One empty-state pattern; Artists gets the same call to action; default smart playlists are listed only once the library has tracks | Hide the default lists in the data | I-E2, I-E6; data behaviour unchanged |
| UX-D27 | Drag and drop with spring-loaded Playlists rail item; menu equivalents for each target | Drop only onto the visible list | A drop needs a reachable target |
| UX-D28 | Provider lists in fixed priority order with switches | Reorderable lists | No stored order key; avoids a format change |
| UX-D29 | **One** shortcuts sheet (`?`, generated from the shortcut definitions), reached from About; the Settings Shortcuts tab goes | Keep both copies | I-S5, X-9 |
| UX-D30 | List-detail for **Artists and Playlists** when the content area is ≥ 720 dp; with the supporting pane open (rail 80 dp, the Large extended rail auto-collapses) that means a window ≥ 1160 dp, below which they fall back to a pushed page with the selection kept (§2.2). Albums, Tracks and Settings follow their own rules (Settings is list-detail on wide) | List-detail for every Library tab; keep the 220 dp extended rail with the pane open | A grid needs full width; 220 + 360 dp would leave 620 dp at 1200 dp |
| UX-D31 | The **Tracks** tab exists on every size class | Compact without Tracks (Compose) | Q-N1; one IA |
| UX-D32 | Keyboard: focused widget wins; plain keys are tier 1, chords are tier 2 (§9.1; play/pause is `Space` and `Ctrl+Space`); `Esc` closes a layer only; iced bindings kept | Re-map the arrows; drop tier 1 | Q-N6; no muscle-memory loss, no clash with lists |
| UX-D33 | The UI owns confirmation snackbars for user actions; engine `Notice` is for background events; notices get codes (**GAP-E6**) | Show every notice | Prevents double toasts and Undo-less messages |
| UX-D34 | Settings: rows carry a one-line description; dependent rows are disabled with a reason; search shows real controls | Tooltips; link results | I-S3, X-10 |
| UX-D35 | Recent searches: 10 entries, UI state, clearable | Not stored; stored in the settings file as a setting | Q-F5; **GAP-U1** |
| UX-D36 | Light and dark (and System) are in scope and golden-tested; high-contrast variants are **out of scope** for 2.0.0 | A contrast-level scheme | Q-X6: it would add a feature beyond iced parity and change the D-13 colour recipe |
| UX-D37 | Compact targets are set at or below the **inferred** Compose counts and re-baselined when the owner provides measurements (WP6.5) | Block on a device run | Q-X5; the one step-count exception is T6 (§5.1, §13) |
| UX-D38 | Play / Shuffle on a library page act on **what is shown** (filtered and sorted) and say so in the tooltip | Always the whole library | I-L3 |
| UX-D39 | Missing-files wording and flow of §4.11, including "Remove anyway" for unreachable roots | Silent prune | ADR 0001 C2 asks this spec for the wording |
| UX-D40 | The heart collection is **Favorites**; actions read "Add to favorites" / "Remove from favorites" | "Liked songs"; "Like" | Keeps the iced name while removing its mixed vocabulary (§10.3) |
| UX-D41 | `DiscordFetchArtwork` lives in **Integrations** | Online sources | Q-S4: it is a Discord behaviour; the subtitle points to the providers |
| UX-D42 | Library sources are **one list** with a platform picker (folders, SAF trees, bookmarks) | Separate desktop and Android lists | Q-S7; one concept |

---

## 15. Engine, core and bridge gaps

Nothing here is implemented by this WP. Each is needed by a P5 WP; the coordinator decides the owner (plan §0 rule 4,
shared enums). "Fallback" is what the UI does until the gap is closed so that no WP is blocked.

| ID | What is missing | Needed by | Fallback until closed |
|---|---|---|---|
| **GAP-Q1** (**closed**, WP5.16b) | Text and chip filters on `albums_page`, `artists_page`, `tracks_page`; `TrackSummary` carries `year` and `added_at` (tracks' "Recently added" chip uses the album's `added_at`, coordinator decision) | WP5.2 (filter, chips, Recently added). **Blocks P5 exit** (Appendix B UX row "filter, sort and view in every library view") | Filter field and chips ship hidden only as a stage, never at exit |
| **GAP-C1** (**closed**, WP5.16b) | Search folding: NFKC width + case + Latin/Vietnamese diacritics (`đ/Đ → d`) + hiragana ⇄ katakana equal (no kanji/romaji transliteration; owner decision 2026-12-13) and word-AND matching; 0.1–4 ms on 20k multilingual tracks (under 50 ms target) | WP5.12 | Substring search (iced behaviour) |
| **GAP-B1** (**closed**, WP5.16a + WP5.16b) | Bridge functions that take keys or a `TrackScope` (incl. `Albums { sort, filter }` and `AlbumKeys`) and build `PlayableTrack`s in Rust (`PlaySource`, `InsertPlayNext`, `InsertIntoQueue`), so no track list crosses FFI | WP4.1 stubs, WP5.0, WP5.2 | Bridge sends pages of at most 500 rows |
| **GAP-B2** (**closed**, WP5.16c) | Single-track online lyrics fetch ("Search online"), lyric picker (`search_online_lyrics`, `apply_lyrics`), online cover fetch / picker for one album (`search_online_album_covers`, `set_album_cover_from_urls`) | WP5.3, WP5.6. **Blocks P5 exit** (Appendix B: Library "cover picker", Lyrics "lyric picker") | Batch fetch only, as a stage |
| **GAP-B3** (**closed**, WP5.16c) | Artist pictures: change, reset, refresh (`change/reset/refresh_artist_picture`, `artist_picture` query, `ArtistPictureChanged` event; 1.0 `to_lowercase` keys) | WP5.2, WP5.5. **Blocks P5 exit** (Appendix B: Library "artist pictures") | Menu items hidden, as a stage |
| **GAP-B4** (**closed**, WP5.16c) | Spotify / YouTube Music link import (`preview_playlist_link_import`, `create_playlist_from_link_import` over `azurose-online::playlist_import`) | WP5.6. **Blocks P5 exit**: iced 1.0.0 has this import; it is not named in Appendix B, so the coordinator confirms scope | Menu item hidden, as a stage |
| **GAP-E2** (**closed**, WP5.16a) | `MoveInQueue` across the Play next and source sections (today `CrossSection` is refused) | WP5.4 (optional) | Reorder inside a section; "Play next" from the row menu |
| **GAP-E3** (**closed**, WP5.16a) | A `ClearQueue` scope that clears everything upcoming and keeps the current track (today `ClearQueue(All)` stops playback even when the current track is in Play next) | WP5.4; blocks UX-D19 and the T4c measurement | "Clear queue" hidden whenever `ClearQueue(All/Source)` would stop the current track; "Clear play next" hidden when the current track is in Play next |
| **GAP-E4** (**closed**, WP5.16a; smart playlists too) | A single-slot, time-boxed Undo journal for queue edits (remove, clear, move) and for playlist deletion, checked against the queue revision / collections generation | WP5.4, WP5.2 | Playlist delete confirms; queue edits have no Undo, which is worse than §5.1 promises, so close this gap before WP5.4 ships (it blocks the §5.1 T4 targets) |
| **GAP-E5** | `MissingTracks` does not separate safe-missing from suspect roots (ADR 0001 C2) | WP5.6 | One wording, "Remove" |
| **GAP-E6** (**closed**, WP5.16d) | Notices with a stable `NoticeCode` and `params` alongside fallback `text` | WP5.1 | Drop `Success`/`Info` after user actions, show `Warn`/`Error` verbatim (§10.4) |
| **GAP-E7** (**closed**, WP5.16b) | Album-scoped ReplayGain scan (`Library::ScanReplayGainAlbum`, Compose album ⋮ item); `ScanReplayGain` is library-wide | WP5.2 / WP6.5. Blocks **Android parity** (a Compose album ⋮ item) | Library-wide only (Settings → Playback) |
| **GAP-B5** (**closed**, WP5.16d) | `inspect_backup_zip` exposed in the bridge (`ZipArchiveSummary`: `is_single_playlist_export`, `has_collections`, `has_stats`, `has_settings`, playlist / smart / favorite counts) before `ImportCollectionsZip` | WP5.6 (UX-D14) | Every ZIP imports as Merge; Replace is hidden |
| **GAP-E8** (**closed**, WP5.16d) | `BitPerfectReason` list on `DirectStatus` / `StreamInfo` / `AudioState` (volume, EQ, ReplayGain, resampling, channel mixing, bit-depth reduction, lossy codec, shared output, hardware unavailable) | WP5.1 (UX-D6) | Chip reads "Not bit-perfect" with the generic tooltip of §2.4 |
| **GAP-E9** (**closed**, WP5.16d) | `Audio::OutputDeviceLost { device_id, device_name }` coded event + `ProjectionState.outputDeviceLost` (clears on output switch or device return) | WP5.1 (§8.1) | The UI infers it from `DevicesUpdated` and shows the state of §8.1 |
| **GAP-U1** (**closed**, WP5.16d) | UI state under a `ui.` prefix in `Settings.extra` (`ui_state` / `set_ui_state`, prefix-validated and device-local in backups: recent searches, pane tab/open state, per-tab view mode, window size, `ui.locale`) | WP4.2/WP5.1 | In-memory only |

---

## 16. Mapping to work packages

| WP | Sections of this spec |
|---|---|
| 5.0 composite widgets and `core/actions/` | §3.2, §7, §10, §8.2 (state parts) |
| 5.1 shell | §2, §4.1, §4.7 (mini), §10.4, §8.4 |
| 5.2 library | §4.2–§4.4, §5.5, §6.2 (Library), §7.1 (album, artist, playlist) |
| 5.3 full player and lyrics | §4.6 (Lyrics), §4.7 |
| 5.4 queue and pane | §4.6, §5.3, §7.1 (queue), §8.1 (S9) |
| 5.5 settings | §4.8, §6 |
| 5.6 overlays | §3.2, §4.11, §8.3 |
| 5.7 stats and recap | §4.9, §6.2 (History and recaps) |
| 5.8 desktop integration | §2.4 (mini window), §6.2 (Integrations) |
| 5.9 keyboard | §9 |
| 5.12 search | §4.5, §5.5, GAP-C1 |
| 5.13 onboarding and states | §4.10, §8 |
| 5.14 drag and drop | §5.4 |
| 5.15 acceptance | §5.1 (record the measured columns here) |
| 6.5 mobile UI | §4 Compact wireframes, §5.1 Compact column |
| 10.2 YTM wiring | §2.6, §6.4 |
