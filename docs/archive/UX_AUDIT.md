# Azurose — UX Audit (WP4.8)

> **Status:** input to WP4.9 (`docs/UX_SPEC.md`) · **Written:** 2026-12-13 · **Branch:** `p4/wp4.8-ux-audit`
> **Scope:** analysis only. It describes what exists, where it hurts, and what to ask the owner. It proposes no final
> designs; anything design-shaped is an open question in §8.
> **Subjects:** desktop **iced 1.0.0** (tag `legacy-desktop-1.0.0`) and Android **Compose 1.0.1** (tag
> `legacy-android-1.0.1`, source under `legacy/android/`). Tracked in git; the repository is public, so the library used
> for the captures is synthetic.

---

## 0. How to read this document

### 0.1 Evidence labels

Every finding carries one of these labels, so WP4.9 knows how much to trust it.

| Label | Meaning |
|---|---|
| **[O]** | **Observed.** Seen in a frame captured from the running iced 1.0.0 build (index in §9.1). |
| **[S]** | **From source only.** Read from the code; not seen running. |
| **[R]** | **Repo screenshot.** Seen in one of the four Android README screenshots (`legacy/android/assets/screenshots/`): library, now playing, lyrics, equalizer. |
| **[I]** | **Inferred.** A step count or behaviour derived from the structure of the source, not from a device. |

### 0.2 What was and was not observed

| Area | Status |
|---|---|
| iced 1.0.0 built from the tag and run under Xvfb with a seeded scratch app dir | **Done.** About 100 frames captured and viewed; 27 are committed (§9.1). |
| Every screen and overlay of iced | **Mostly observed.** Not captured: cover picker, lyric picker, Spotify / YT Music import modal, ZIP-replace confirm, YouTube Music (the feature is off by default), hover states beyond the album-card play button, and the bottom of the Playlists page (the backup card; **[S]** only). |
| Light theme | **Not observed as a separate screen.** `AZUROSE_THEME` overrides the settings value; one frame was rendered light, and the Settings page still showed "Dark" selected because of that override (a harness artefact, not an app bug). |
| Toasts, "missing files" confirm and the "Background play" prompt | **Observed, but injected.** The harness fires fake controller events for them. They show the layout, not real triggers. |
| Drag-reorder in a playlist | **Observed through the harness's simulated drag.** No real pointer was used. |
| Compose 1.0.1 | **Source only, plus four README screenshots [R].** No device or emulator was run and the owner provided no screenshots. All Compose step counts are **[I]**. |
| Real audio, DAC, Wayland, high-DPI | **Not covered.** Audio went to mpv's `null` device; the output list in the sound popup therefore shows this machine's real devices, and those frames are not committed. |
| Timing | The debug build under software Vulkan (lavapipe) renders 1–3 frames per second. **No latency or animation judgement is made here.** |

### 0.3 Method

1. Built `legacy-desktop-1.0.0` in a separate worktree (`cargo build -p azurose-app`, debug, about 1 min 10 s; no missing
   system packages).
2. Generated a synthetic library with ffmpeg: 56 tracks, 14 albums, 8 artists, mixed FLAC 16/44.1, FLAC 24/96, FLAC 24/192,
   MP3, Opus and M4A; gradient covers (two albums deliberately cover-less); a two-disc album; very long titles; Unicode
   names; a compilation; loose files with no tags; two `.lrc` sidecars; one artist named exactly `Ado`, because the
   harness's `artist` and `search` steps hard-code that key. The app scanned it itself. A script then added five
   playlists (one empty), three smart playlists, 11 liked tracks, 560 synthetic listens across 2025–2026, and a restored
   12-track queue session. The contract fixtures under `contracts/fixtures/desktop-1.0.0` were used as the format guide.
3. Drove the app with `AZUROSE_SHOT` / `AZUROSE_SHOT_STEPS` (the steps listed in `docs/DEVELOPMENT.md` §6).
4. Read the Compose source (`legacy/android/android/app/src/main/kotlin/dev/okarin/azurose/`, about 31k lines) for
   navigation, every screen's states and actions, and the settings surface.
5. Counted steps from the UI's affordances and message handlers, not from harness steps (the harness sends messages
   directly, so it would under-count).

### 0.3.1 Harness notes (for anyone repeating this)

- Under Xvfb the GL/EGL path picked the Wayland platform and panicked ("incompatible window kind"), so the run used
  **Vulkan on lavapipe** (`WGPU_BACKEND=vulkan`, `VK_DRIVER_FILES=…/lvp_icd.json`) with `WAYLAND_DISPLAY` unset.
- The seed set `AudioDevice` to `null`, which maps to mpv's paced `ao=null`. ALSA's own `null` PCM does not pace and
  made the queue run through in seconds.
- All online providers were switched off in the seed, so no request left the machine.
- The `/tmp` tmpfs was 94 % full, so the legacy worktree and the build target live under `/var/tmp/wp48/`.

### 0.4 Vocabulary

- **Pain point tags:** **P1** settings · **P2** queue / now playing · **P3** navigation · **P4** search and filtering
  (the four owner pain points of §3.7).
- **Severity:** **High** — blocks or badly slows a main task, or loses data or trust. **Medium** — a clear friction or
  inconsistency. **Low** — polish.
- Issue ids: `I-…` for iced, `A-…` for Compose.
- A **step** (action) is one discrete input: a click, tap, key chord, drag or long-press. Typing is counted as one
  "type", reported separately. Scrolling is counted as "scroll" when it is needed to find the control.

---

## 1. Summary

| Pain point | The strongest evidence |
|---|---|
| **P1 Settings** | The setting you want is often **not in Settings**. ReplayGain mode, crossfade, output device and the EQ switch live only in the player-bar sound popup **[O]**. History import/export/clear is in Stats **[O]**; the backup ZIP is at the bottom of Playlists **[S]**; "Listening stats & recap" is under *Library* **[O]**. Desktop Settings has five tabs and no search; Android has one 11-panel scroll plus an EQ toggle, with audio controls duplicated in the player sheet **[S]**. The plan's counts "57 desktop / 43 Android" include the catch-all `extra` bag; the typed fields are **56 and 42** (§7). |
| **P2 Queue / now playing** | The desktop queue **cannot be reordered** and has no undo **[O/S]**; "Clear all" acts at once with no confirm and no undo **[S]**. There are two unrelated queue UIs (popup and full-player tab) **[O]**. The player bar shows no output / bit-perfect status; the only status is a static pill in the full player **[O/S]**. Lyrics exist only inside the full player, which replaces the whole window **[O]**. Android has drag-reorder and a "queued manually" count, but the queue is reachable only inside the expanded player **[S]**. Neither app has undo anywhere **[S]**. |
| **P3 Navigation** | Desktop and Android disagree on the model. Desktop: six top tabs where three of them (Albums, Tracks, Artists) are *views of one library*. Android: five bottom tabs, with Library holding *Albums | Artists* (no Tracks view). On Android, **Stats disappears from the bar when YouTube Music is enabled** **[S]**. Back semantics differ (Esc returns to the previous tab on desktop; back always returns to Library on Android) **[S]**. The desktop has no keyboard route between pages **[S]**. |
| **P4 Search and filtering** | No in-view filter on either platform. Desktop global search is **substring only** over track title and artist (and album / artist names), shown as large cards; **Enter does nothing** in the search box **[S]**; there is no keyboard path through results. The desktop Tracks list has no album, quality or year columns **[O]**, so quality cannot be seen or filtered. Android has result-type chips but no autofocus on the field **[S]**. |
| **Cross-cutting** | No undo, no multi-select bulk actions (desktop none; Android only "delete albums"), no onboarding on first run **[O]**, artist names containing `&` are split into separate artists (`Cinder & Salt` → `Cinder`, `Salt`) in Library and Stats **[O]**, and the keyboard reaches 0 of about 20 catalogue actions **[S]**. |

**Step-count baselines for the §3.7 table are in §6.** In short, on iced: play an album is **1** (hover ▶) or 2 actions;
find-and-play is **Ctrl+F, type, then a mouse click** (Enter does nothing); add to a playlist is **2**; remove a queue
item is **2**, with **no way to reorder** and no undo; switch output is **2**; changing a setting by name has **no search**
and needs 2–4 actions plus a scroll, and some settings are in the wrong place to find.

---

## 2. Information architecture today

### 2.1 Side by side

| | Desktop iced 1.0.0 | Android Compose 1.0.1 |
|---|---|---|
| Primary navigation | Top bar, pill tabs: **Albums · Tracks · Artists · Playlists · Stats** (+ **YouTube** when enabled) **[O]** | Bottom `NavigationBar`: **Library · Playlists · Search · Stats** (or **YT Music** in Stats' slot) **· Settings** **[S][R]** |
| Library | Three top-level tabs, each a grid/list with *Play all*, *Shuffle*, *Sort*, *Descending* **[O]** | One tab with an in-page `Albums | Artists` tab row; header icons: Stats, Rescan, Sort **[S][R]** |
| Tracks view | Yes (a "Tracks" tab) **[O]** | **None**. Tracks only appear inside albums, playlists, search and Stats **[S]** |
| Search | A field in the top bar (placeholder "Search library… (Ctrl+F)") **and** a Search page shown in place of the current tab (not highlighted in the tab row) **[O]** | A bottom-bar tab with its own field and type chips **[S]** |
| Settings | Icon + label button at the right of the top bar; five in-page tabs **General · Library · Online · Equalizer · Shortcuts** **[O]** | A bottom-bar tab; two segments **General · Equalizer**; General is one scroll of 11 panels **[S][R]** |
| Add music | Top-bar button → menu "Scan folder / Scan files" **[O]** | Settings → Library → *Add folder*, or the empty-library buttons **[S]** |
| Now playing | Persistent player bar (all pages) + a full-screen player that **replaces the whole window** (key `F`) + a separate 400×122 mini-player window (`Ctrl+M`) **[O]** | A mini bar above the nav bar + a full-screen player (tap or swipe up) with *Cover · Lyrics · Queue* tabs **[S][R]** |
| Queue | Popup above the player bar **and** a "Next in queue" tab inside the full player **[O]** | A tab inside the full player only **[S][R]** |
| Back | Page-specific "← Library", "← Back", "← Playlists" button; `Esc` closes one layer, else goes back **[O][S]** | System back; pops route, then closes the player, then goes to Library from any other tab **[S]** |
| Window size classes | One layout; the top bar collapses its buttons to icons below about 1060 px **[O]**; minimum 900×700 **[S]** | One phone layout everywhere; no rail or two-pane layout **[S]** |
| YouTube Music | A sixth top tab when enabled **[S]** | Replaces **Stats** in the bottom bar when enabled **[S]** |

### 2.2 Where each capability lives (the "feature to place" map)

This table is the main input for WP4.9's IA. The two columns show how scattered some features are.

| Capability | Desktop location | Android location |
|---|---|---|
| ReplayGain **mode** (Off / Track / Album) | Player-bar sound popup only **[O]** | Settings → Audio panel **and** the player's volume/EQ sheet **[S]** |
| Crossfade | Sound popup only **[O]** | Settings → Audio **and** player sheet **[S]** |
| Output device, Direct / bit-perfect | Sound popup only **[O]** | USB DAC toggle in Settings → Audio **and** player sheet; shared output has no picker **[S]** |
| EQ on/off and profiles | Sound popup (switch + presets) **and** Settings → Equalizer **[O]** | Settings → Equalizer segment; button "Open parametric EQ" in the Audio panel; player sheet **[S][R]** |
| ReplayGain **scan** | Settings → General → Audio & system **[O]** | Settings → ReplayGain panel; album ⋮ menu **[S]** |
| Library folders, watch, scan on startup | Settings → Library **[O]** | Settings → Library panel (SAF folders + MediaStore switch) **[S]** |
| Listening-history on/off and recap pop-ups | Settings → **Library** tab **[O]** | Settings → "Listening history" panel **[S]** |
| History import / export / clear | **Stats → History** page ("Data & import" in the empty state) **[O]** | **Stats** screen ("Your history" card) **[S]** |
| Backup ZIP (export / import, Merge / Replace) | **Bottom of the Playlists page**, "Playlists & backup" card **[S]** | **Playlists** → ⬇ "Backup" sheet **[S]** |
| M3U import, Spotify / YT Music import | Playlists page buttons **[O]** | Same Backup sheet **[S]** |
| Cover resync, artist-picture refresh, batch lyrics | Settings → **Online** **[O]** | Settings → Online artwork / Artist pictures / Lyrics panels **[S]** |
| Keyboard shortcuts list | Settings → Shortcuts tab **and** the `?` modal (two copies) **[O]** | n/a |
| Colour scheme, accent from cover | Settings → General → Appearance **[O]** | Settings → Appearance panel **[S]** |
| GPU, display backend, window control bar, animations | Settings → General → Graphics & display **[O]** | n/a |
| Tray, Discord | Settings → General → Audio & system (mixed with ReplayGain and ALSA) **[O]** | n/a |
| Battery optimisation | n/a | Settings → System panel **and** inside USB advanced options **[S]** |

---

## 3. Desktop (iced 1.0.0) screen audit

Frames are in `docs/ux-audit/` (names in §9.1).

### 3.1 Shell: top bar, player bar, mini-player

- **Purpose and actions.** Top bar: logo (click opens the shortcuts modal), page tabs, search field, *Add music* menu,
  *Settings*, window controls (optional, `ShowTitlebar`). Player bar: cover + title + like, shuffle / previous / play /
  next / repeat, seek bar with times, mute + volume slider, and four icon buttons (add current track to a playlist, queue,
  sound/EQ popup, mini-player) plus full-screen **[O]** (`iced-01`, `iced-27`).
- **States present.** No track loaded ("No track loaded / Select an album to begin") **[O]**; playing and paused **[O]**;
  liked **[O]**; narrow window (icon-only buttons) **[O]** (`iced-23`).
- **States missing.** Buffering and error state for a missing or unreadable file in the bar **[S]**; any
  output / bit-perfect status; queue length or "up next" preview; a scan-in-progress indicator on the bar (scans show only
  as toasts) **[O]**.
- **Issues**
  - **I-N1 · High · P3.** The top tabs mix a library *view* (Albums, Tracks, Artists) with *destinations* (Playlists,
    Stats). There is no single "Library" entry and no Library-level filter. Android folds Albums and Artists under
    one Library tab. **[O]**
  - **I-Q4 · Medium · P2.** The player bar has no output or bit-perfect indicator. Output, EQ, ReplayGain and crossfade
    sit behind an unlabeled sliders icon; the only "Shared output" / "Bit-perfect" status is a **static** pill in the
    full player (it is plain text in a container, not a button). A user browsing the library cannot tell whether
    playback is bit-perfect. **[O][S]**
  - **I-N6 · Medium · P3.** The mini-player is a separate 400×122 window with no queue or lyrics, reached by `Ctrl+M` or a
    bar icon; the icon for it (a picture-in-picture glyph) is easy to mistake for full screen. **[O]** (`iced-27`)
  - **I-N3 · Low · P3.** Below about 1060 px the top bar turns *Add music* and *Settings* into bare icons and shortens
    the search placeholder to "Search…", dropping the `Ctrl+F` hint. **[O]** (`iced-23`)
  - **I-N7 · Medium · P3.** No keyboard route between pages (no tab shortcuts, no shortcut for Settings). **[S]**

### 3.2 Library: Albums, Tracks, Artists

- **Purpose and actions.** Browse the local library as a card grid (Albums, Artists) or a table (Tracks). Page actions:
  *Play all*, *Shuffle*, *Sort* (menu: Date added, Name, Artist, Year, Last played, Play count) and a separate
  *Descending* toggle **[O]** (`iced-01`, `iced-02`). Per card: hover shows a ▶ overlay that plays the album;
  click opens the album; right-click (or the ⋮ on a row) opens a context menu **[O]** (`iced-04`). Track rows: heart and ⋮
  appear on hover; click plays from that row **[O]** (`iced-05`). Drop files or folders anywhere to add them **[S]**.
- **Album context menu** (`iced-04`): Play next, Add all to queue, Like all tracks, Edit album tags, **Delete album**
  (danger style), then an "Add to playlist" list of every playlist, truncated names. **Track menu:** Remove / Add favorite,
  Edit tags, Play next, Add to queue, Remove from playlist (inside a playlist), Add to playlist list **[O]**. **Artist:** play/queue, change/reset artist image **[S]**.
- **States present.** Populated grid; hover; empty library with a call to action in Albums and Tracks **[O]**
  (`iced-24`); letter-tile placeholder for cover-less albums (`D`, `K`) **[O]**.
- **States missing.**
  - Loading: none shown (cached data appears at once); a first scan on a big library has no in-page indicator beyond
    toasts **[O]**.
  - Partial: no "scan in progress, N albums so far" state; no "N files failed to read" summary page **[S]**.
  - Filtered-empty: there is no filter, so no state for it.
  - Artists: the empty state is plain text with **no** call to action, unlike Albums and Tracks **[O]** (`iced-24` shows
    the Albums card with a button; the plain-text Artists state was seen in an uncommitted capture).
- **Issues**
  - **I-F1 · High · P4.** No in-view filter, no chips (Liked, Hi-res, Lossless, Recently added). The only controls are
    sort field and direction. **[O]**
  - **I-F1b · High · P4.** The Tracks table shows `#`, title + artist, a heart and a duration. It has **no album, year,
    codec, bit depth or sample-rate column** and no sort by them, so quality cannot be seen or filtered in the list.
    The `#` column is the *album track number* (several rows show `01`, `02`, …), not a row index. **[O]** (`iced-05`)
  - **I-F5 · High · P4 / data.** The artist grouping splits `Cinder & Salt` into two artists, **Cinder** and **Salt**,
    each with half the albums, in the Artists grid and in Stats. This is a data rule in core (`split_artists` in
    `azurose-core/src/models.rs`, with a separator regex and an exception list), not a view bug. It is probably
    intended collaborator splitting, but a band named `A & B` is split.
    **[O]** (`iced-06`) → open question Q-D3.
  - **I-M1 · Medium · P2/P4.** No multi-select. Bulk actions exist only at album, playlist or artist scope (via the
    context menu). Add several unrelated tracks to a playlist = N × 2 actions. **[S]**
  - **I-L2 · Medium · —.** *Delete album* sits in the same context menu as *Play next*, one row above the playlist list.
    The confirm dialog exists, but removal is irreversible apart from a rescan. **[O]**
  - **I-L3 · Low · P2.** "Play all" / "Shuffle" are buttons on every page, including Artists, with no hint of what scope
    they cover (the whole library in current sort order; after Play all the queue is the whole library, 56 rows in the
    seed). **[O]**

### 3.3 Album, artist and playlist detail pages

- **Purpose and actions.** A tinted header (cover, title, artist, year, format chip such as `FLAC / 16BIT / 44.1KHZ`,
  track count) over a track table. Actions: ▶ play, shuffle, queue-all, ♡ like-all, ⋮ menu (Play next, Add all to queue,
  Edit album tags, Delete album) **[O]** (`iced-07`). The artist page shows a most-played list and the artist's albums
  **[O]**. Playlists add a pencil for rename and, in the ⋮ menu, Change/Remove cover, Export M3U8, Export ZIP, Delete
  **[S]**. **Playlists and albums with no track numbers can be reordered by holding a row and dragging** **[O]**
  (`iced-26`, simulated drag).
- **States present.** Populated; liked rows; reorder in progress with a lifted row **[O]**.
- **States missing.** Album with missing files (a per-row "file not found" state) **[S]**; a playlist with some
  unmatched tracks after import **[S]**; reorder-failed; undo after removing a track from a playlist (it is immediate).
- **Issues**
  - **I-N4 · Low · P3.** The back button's label differs per page ("← Library" on artist, "← Back" on album,
    "← Playlists" on a playlist) and there is no breadcrumb. **[O]**
  - **I-Q2b · Medium · P2.** Reorder is a *hold-then-drag* gesture with no visible handle and no keyboard alternative;
    only available here, not in the queue. **[O][S]**
  - **I-U1 · Medium · —.** Removing a track from a playlist is immediate and silent; there is no Undo. **[S]**

### 3.4 Playlists overview, smart playlist editor, create / import

- **Purpose and actions.** A card grid: Favorites (heart cover), custom playlists, then smart playlists. Buttons:
  *New playlist*, *New smart playlist*, *Import playlist* (M3U/M3U8 or an Azurose ZIP), *Spotify / YT Music* (match a
  public link against local files) **[O]** (`iced-09`). A header count "5 custom · 3 smart". Below the grid, a
  "Playlists & backup" card: Merge / Replace switch, *Export collections (.ZIP)*, *Import playlist / backup* **[S]**.
  The smart editor has Match All/Any, rules (field, operator, value), order, limit, and a live "N tracks match" line
  **[O]** (`iced-10`). Create is a one-field modal **[O]**.
- **States present.** Populated; empty custom list; the "new playlist" modal; a smart list with a live count **[O]**.
  Fresh installs show Favorites plus four default smart playlists with letter placeholders (`H`, `A`, `O`, `F`) and
  "0 custom · 4 smart" **[O]** (uncommitted first-run capture).
- **States missing.** Import in progress and import result summary (what matched / what did not) beyond a toast **[S]**;
  empty-playlist call to action ("Add songs"); smart-rule validation messages beyond a disabled *Create* **[O]**
  (the *Create* button is greyed with no reason shown when the name is empty).
- **Issues**
  - **I-S9 · High · P1.** Backup / restore (the data-safety feature) is the **last card of the Playlists page**, below the
    fold, mixed with playlist import, and is not in Settings. A user looking for "Backup" in Settings finds nothing. **[S]**
  - **I-P1 · Medium · P3.** Two import paths for the same ZIP: the top "Import playlist" button and the bottom
    "Import playlist / backup" button, with different tooltips. **[S]**
  - **I-P2 · Low · —.** The overview mixes two concepts (custom and smart lists) with only a small count to tell them
    apart; section headings read "Playlists (6)" (Favorites counted as a playlist) and a "Smart playlists" section below the fold (three in the seed; `iced-09` shows "5 custom · 3 smart"). **[O]**

### 3.5 Search

- **Purpose and actions.** Typing in the top-bar field switches the page to Search. Tabs: All, Tracks, Albums, Artists,
  Playlists; a "Query · ado" chip; results as **large cover cards** (up to 120 per group; "more" text beyond that).
  Clicking a track card plays the *result list* from that card **[O][S]** (`iced-11`).
- **Matching** (**[S]**, `app/search.rs`). A case-folded *substring* test (`to_lowercase`, no diacritic folding):
  tracks by title and artist; albums by name and album artist; artists by name; playlists by name. Not searched: a
  track's album name, genre, year, format, lyrics. Index built when the Search page first opens.
- **States present.** Idle ("Search ready / Type to search the library") **[S]**, results **[O]**, none ("Nothing found /
  Nothing matches the search") **[S]**.
- **States missing.** Recent searches; suggestions; "searching…" for large libraries; filter chips (type is the only
  filter); a "show all N" control that is keyboard-reachable.
- **Issues**
  - **I-F3 · High · P4.** `Enter` in the search field does nothing: the `text_input` has no `on_submit`. The field
    has no Up/Down result navigation, no `Shift+Enter` queue action and no focus hand-off to the results. Play requires a
    mouse click on a card. **[S]**
  - **I-F2 · High · P4.** Substring-only matching; a query such as `alvdans` does not find `Älvdans` (no diacritic
    folding), and `lights northern` finds nothing (no token matching). **[S]** (the first claim follows from
    `fold` = `to_lowercase`; not run in the app).
  - **I-F6 · Medium · P4.** Tracks are shown as cover cards: 7 results already fill two rows at 1200 px, so a
    300-result query is a long scroll with no dense mode; the "Tracks" group heading and its count come first and push
    Albums / Artists / Playlists below the fold. **[O]**
  - **I-N2 · Medium · P3.** Search is not a highlighted tab (it shows under the previous tab's pill state), and `Esc`
    returns to the previous page. A user can end up with an empty field and a Search page after clearing the text. **[O]**

### 3.6 Queue popup, "add to playlist" popup and the sound popup

- **Queue popup** (`iced-12`). A floating panel above the player bar: title "Queue", **Clear all**, ✕, then "Now playing" and
  "Up next" with numbered rows (cover, title, artist, ✕). Click a row to jump to it. **[O]**
- **Add-to-playlist popup** (`iced-13`). Title "Add to playlist", the current track, a checkbox row per playlist with its
  track count, and "+ New playlist". Toggling a row adds or removes the track immediately. **[O]**
- **Sound popup.** Shared output (System Default), Direct outputs "· Bit-perfect" per detected device, an Equalizer
  switch with the active profile, a miniature response curve, preset chips (Flat, Harman, Bass, Vocal, V-shape, Warm),
  ReplayGain (Off / Track / Album), Crossfade chips (Off, 2 s … 12 s) **[O]** (not committed: it lists this machine's
  real audio device).
- **States present.** Empty queue ("End of queue") **[O]**; populated **[O]**; no direct devices (the Direct list is
  absent) **[S]**.
- **States missing.** Undo for ✕ and Clear all; queue duration / count in the popup; a loading state while devices are
  probed; an error state when a Direct device fails to open (only a toast) **[S]**.
- **Issues**
  - **I-Q2 · High · P2.** **No reorder.** There is no drag widget in `overlays/popups.rs` or `features/fullscreen/view.rs`;
    the only reorder code is in playlist and album detail. To move a track you must remove it and re-add it elsewhere. **[S]**
  - **I-Q2c · High · P2.** ✕ removes immediately; **Clear all** sends `ClearQueue` with no confirm and no undo, and its
    scope (whether the currently playing track is cleared and playback stops) is not stated on screen. **[S]**
  - **I-Q1 · High · P2.** Two different queue UIs (this popup and the full-player "Next in queue" tab, `iced-14`) with
    different row layouts; neither offers *Save as playlist*, *Play next* vs *Add to queue* distinction, or a count. The
    popup covers the library content and the bottom-right of Settings **[O]** (`iced-12`, and the narrow shots).
  - **I-Q4b · Medium · P2.** Output, ReplayGain and crossfade appear in a popup with no label on the button (a "sliders"
    glyph), and EQ appears **again** under Settings → Equalizer. Two switches for the same state. **[O]**
  - **I-P3 · Low · P2.** In the add-to-playlist popup a checked row means "already in this playlist" and clicking it
    **removes** the track; the same affordance adds and removes, and the effect is not announced. **[O]**

### 3.7 Full player (replaces the window)

- **Purpose and actions.** A tinted full-window view: close chevron, "Now playing" + album name, a mute icon and an
  audio-panel icon at the top right; large cover; title, artist, like; a spec line `FLAC · 44.1 kHz · 16-bit · 124 kbps`
  plus a "Shared output" pill; seek; transport; and a lower card with tabs **Next in queue | Lyrics** **[O]**
  (`iced-14`, `iced-15`). Lyrics highlight the current line for `.lrc` files and show an `LRC` source tag **[O]**.
  Music-video mode exists for YouTube Music **[S]**.
- **States present.** Queue populated; lyrics synced; "End of queue" and "No lyrics for this track" **[O]**; empty player
  (note glyph, no cover) **[O]**.
- **States missing.** Lyrics loading and "search online" (the Android app offers "Search online" inline; here lyric
  fetching lives in the tag editor and Settings) **[S]**; plain (unsynced) lyrics layout **[S]**.
- **Issues**
  - **I-Q5 · Medium · P2.** Lyrics and the queue are only available by leaving the library for a full-window view; there is
    no side pane that stays next to the browsing page. **[O]**
  - **I-Q6 · Low · P2.** The speaker icon at the top right is **mute**; the sliders icon beside it opens the audio panel.
    Neither is labelled. **[S]**
  - **I-N5 · Medium · P3.** While the full player is open the whole navigation (top bar and player bar) is gone; `F` or
    `Esc` returns. **[O]**

### 3.8 Settings (five tabs)

- **Purpose and actions.** A page title plus a segmented control **General · Library · Online · Equalizer · Shortcuts**.
  Each tab is a scroll of cards, one control per row, each with a title, one line of help and a longer tooltip that
  covers adjacent rows (`iced-16`) **[O]**.
- **General:** Appearance (Color scheme System/Light/Dark, Dynamic accent from cover); Graphics & display (Window control
  bar, GPU preference, Display backend, Animations & smooth scroll); Audio & system (Direct ALSA volume sync,
  Auto-scan ReplayGain + *Scan now*, System tray icon, Minimize to tray on close, Discord Rich Presence, Discord album
  artwork) **[O]**.
  **Library** (`iced-17`): Library sources (Auto-watch, Scan on startup, *Add folders*, *Add files*, *Rescan all*, folder
  list with *Remove*), then "Listening stats & recap" (Track listening history, Show monthly & yearly recap) **[O]**.
  **Online** (`iced-18`): YouTube Music enable, Online album artwork (iTunes, Deezer, MusicBrainz, Discogs; *Resync local
  covers*), Artist pictures (several providers; *Refresh artist pictures*), Lyrics providers (four; *Batch fetch
  lyrics*) **[O]**. **Equalizer** (`iced-19`): profile switch, presets, "My profiles" chips with ✕, *Save as / Import /
  Export / Reset*, the response graph, band editor **[O]**. **Shortcuts:** a read-only catalogue **[O]**.
- **States present.** Populated; toggles; a status suffix on some rows (for example `Window control bar · Visible`) **[S]**.
- **States missing.** No search; no "reset to defaults"; no "needs restart" banner (a row says "applies on restart" in its
  help text but nothing offers to restart); disabled-with-reason for rows whose prerequisite is off (the recap toggle's
  tooltip says it "requires Track listening history", but the row stays enabled) **[S]**; `rsgain not found` is shown only
  as a button label **[S]**; a validation state for API keys **[S]**.
- **Issues**
  - **I-S1 · High · P1.** Grouping does not follow what a user is trying to do. "Listening stats & recap" is in *Library*;
    tray and Discord share a card with the ALSA bridge and ReplayGain scanning; GPU and display backend sit one card away
    from colour scheme; ReplayGain mode, crossfade and device are **not on any Settings tab**. **[O]**
  - **I-S1b · High · P1.** Three important groups are not in Settings at all: backup / restore (Playlists page),
    history import / export / clear (Stats), output and playback options (sound popup). **[O][S]**
  - **I-S2 · Medium · P1.** Rare, restart-bound options (GPU, Display backend) have the same weight as everyday ones. **[O]**
  - **I-S3 · Medium · P1.** Rationale lives in hover tooltips that overlap neighbouring rows (`iced-16`); the same
    sentences are unreachable by keyboard or touch. **[O]**
  - **I-S4 · Low · P1.** Content is a fixed column of about 660 px in a 1200 px window, with wide dead margins; at 900 px
    wide it is almost full width (`iced-23`). **[O]**
  - **I-S5 · Low · P1.** The shortcut list exists twice (Settings → Shortcuts and the `?` modal, `iced-20`); both are read-only. **[O]**
  - **I-S6 · Medium · P1.** The first-close "Background play" prompt writes `MinimizeToTray` through a modal with
    "Remember my choice", a third place that controls the same setting as the General tab toggle. **[O]** (injected)
  - **I-S7 · Low · P1.** The `DiscordClientId` and `SidebarVisible` fields exist in the file but have no control (§7). **[S]**

### 3.9 Stats and recaps

- **Purpose and actions.** A page with period chips (This week, 4 weeks, 6 months, Lifetime), a month picker and a year
  picker with prev/next arrows, section tabs **Overview · Tracks · Artists · Albums · History**, and an **Open recap**
  button when a month or year is selected **[O]** (`iced-21`). Overview: six KPI cards (Listening time with a vs-previous
  delta, Plays, Tracks, Artists, Albums, Active days with best streak), an activity bar chart, listening clock, weekdays
  **[O]**. Top lists show plays and minutes. **History** holds *Import history*, *Export JSONL*, *Export CSV*, *Clear
  history…* with a double-step confirm, and per-source removal **[S]**. Recaps: a dismissible card
  when a month is due (`iced-22`), and a full-screen, click-through story with a progress strip for the year **[O]**.
- **States present.** Populated; empty ("No listens yet" plus "Data & import" card) **[O]**; picker open **[O]**; recap card
  and story **[O]**.
- **States missing.** Loading for a large history; an import-in-progress state beyond a toast; "stats off" (the tab hides
  entirely when `ListeningStats` is off, so there is no explanation or shortcut to turn it on from here) **[S]**.
- **Issues**
  - **I-T1 · Medium · P3.** Three overlapping time controls (period chips, month picker, year picker) with no visible
    statement of which one is active when they disagree; "4 weeks" stays highlighted while a month is selected. **[O]**
  - **I-T2 · Medium · P1.** Import / export / clear of listening data lives here, while the on/off switch lives in Settings →
    Library. **[O]**
  - **I-T3 · Low · P3.** The Stats tab remains visible with no history, which is good, but turning off listening history
    removes the tab with no hint where it went. **[S]**
  - **I-F5 (repeat).** Artist rows show the split `Cinder` / `Salt` entries. **[O]**

### 3.10 Overlays and editors

| Overlay | Purpose and actions | States seen | Missing | Issues |
|---|---|---|---|---|
| **Context menus** (album, track, playlist, smart, artist) | Item actions + "Add to playlist" list; danger rows in red **[O]** | Populated; "No playlists yet" caption **[S]** | Keyboard open and arrow navigation | **I-C1 · Medium · P3/P2** Opened only by right-click or ⋮; **no keyboard route**. Long playlist names are truncated, and with many playlists the menu has no scroll (not tested). |
| **Album / track tag editor** (`iced-08`) | Cover change / remove / *Fetch online*, text fields, lyrics fetch; "Written into the files. Only changed fields are written." **[O]** | Populated; saving **[S]** | Error per field; unsaved-changes warning on cancel **[S]** | **I-E3 · Low · —** Cover picker and lyric picker are additional modal layers on top of the editor (not captured). |
| **Batch lyrics fetch** (`iced-25`) | Targets (folders/files/library folders), save target Sidecar/Embed/Both, providers, skip existing; can minimise while running **[O]** | Ready; disabled *Start fetch* with the reason "Enable at least one provider" **[O]** | Progress layout while running **[S]** | **I-E4 · Low · P1** Reached from Settings → Online and also by the harness only; no entry from the library. |
| **Confirm dialogs** | "Warning: missing files … Remove from library?"; "Background play"; delete album / playlist **[O]** | Populated | Reversibility wording; the "missing files" prompt is the only prune route | **I-U2 · Medium · —** Confirm is used where undo would do (delete playlist, remove album from library), against principle 7. |
| **Toasts** | Success, error (copy button), scan progress with a progress bar **[O]** | Stacked three deep **[O]** | Action buttons (Undo, Open) | **I-E5 · Low · —** Error toasts can carry a multi-line message and stack above content on the right. |
| **Keyboard shortcuts modal** (`iced-20`) | Grouped list of key chords; `?` toggles **[O]** | Populated | Search | Duplicates Settings → Shortcuts (**I-S5**). |
| **Recap popup / story** | See §3.9 | | | |

### 3.11 First run and empty library

- **Observed on a fresh app dir** (`iced-24` shows the Albums page; the other pages were seen in uncommitted captures): no onboarding; the Albums page shows an empty-state card
  "Library is empty — Use Add music or drop folders and files anywhere in the window" with a filled **Add music**
  button; Tracks is the same; **Artists is plain text without a button**; Playlists shows Favorites (0 tracks) and four
  default smart playlists with letter tiles; Stats shows "No listens yet"; *Play all* and *Shuffle* render as disabled
  buttons, and the *Sort* controls stay active; the player bar reads "No track loaded".
- **Issues**
  - **I-E1 · High · —.** There is no first-run flow: nothing says what to do first on the Playlists, Stats, Settings or
    Search pages; the user must find *Add music* in the top bar. The §3.7 first-run proposal has no counterpart here. **[O]**
  - **I-E2 · Medium · —.** Empty states are inconsistent (card with button, plain text, a page of placeholders, "No listens
    yet" with an import card). **[O]**
  - **I-E6 · Medium · P4.** Four default smart playlists are created on a fresh library, so a new user sees "0 custom ·
    4 smart" before adding any music. **[O]**

---

## 4. Android (Compose 1.0.1) screen audit

Source-based **[S]**, with the four README screenshots **[R]**. `settingsSection`, tab and route model:
`app/Navigation.kt`, shell: `app/AzuroseShell.kt`.

### 4.1 Shell, navigation and mini bar

- **Purpose and actions.** A `NavigationBar` with 5 items (Library, Playlists, Search, Stats **or** YT Music, Settings);
  a `MiniBar` above it whenever a track is loaded: tap or swipe up to expand, swipe left/right to skip, like, next,
  play/pause **[S][R]**. Back handler: close the player, else pop a route, else go to Library from any other tab.
- **States present.** No-track (mini bar hidden); player open overlay; tag editor hides the nav bar **[S]**.
- **States missing.** No large-screen layout (the same bottom bar on a tablet or a desktop-size window) **[S]**; offline
  or permission-denied banners at the shell level (permission prompts exist in `Permissions.kt`) **[S]**.
- **Issues**
  - **A-N1 · High · P3.** **Stats disappears from the bottom bar when YouTube Music is on** (`Stats -> statsTab && !ytmTab`);
    it remains reachable only through the Library header icon and Settings → "Open Stats". Destinations change meaning
    with a settings toggle. **[S]**
  - **A-N3 · Medium · P3.** Back from any non-Library tab goes to **Library**, not to the previous tab. On desktop `Esc`
    returns to the previous tab. **[S]**
  - **A-N4 · Medium · P3.** No adaptive layout: a tablet or Chromebook gets the phone structure. **[S]**

### 4.2 Library (Albums, Artists)

- **Purpose and actions.** Header "Azurose" with a "N albums · N tracks" status line and icons for *Listening stats*,
  *Rescan*, *Sort*; a tab row **Albums | Artists**; a 2-column cover grid **[S][R]**. Long-press an album to enter
  selection; the selection bar offers **Select all / Cancel / Delete** only **[S]**.
- **States present.** "Loading…"; empty ("No music yet" with **Scan** and **Add folder**); scan-running banner; "Library up
  to date" or a count summary banner; error banner with dismiss **[S]**.
- **States missing.** A Tracks view; filter or in-library search; a partial-scan list.
- **Issues**
  - **A-N2 · High · P3/P4.** No Tracks view and no search or filter on the Library page; a track is found only through the
    Search tab. **[S][R]**
  - **A-M1 · Medium · P2.** Multi-select exists but supports only *Delete*; no queue or add-to-playlist bulk action. **[S]**
  - **A-L1 · Low · P3.** The Stats shortcut icon in the Library header is the only always-available route to Stats when
    YouTube Music is on. **[S]**

### 4.3 Album detail, artist detail, tag editor

- **Purpose and actions.** Header with cover, Play / Shuffle, Like album, ⋮ sheet (Play next, Add to queue, Add to
  playlist, Edit album tags, Fetch cover online, Scan ReplayGain, **Remove from library**). Track rows open a track
  sheet: Play next, Add to queue, Favorite, Add to playlist (with "Create and add"), Go to album, Go to artist, Edit tags.
  Artist page: Play all, albums list, Change / Reset artist image. Tag editor is a **route** (not a dialog) with Title,
  Artist, Album, Album artist, Year, Track #, Disc #, cover change / fetch / remove, lyrics **[S]**.
- **States present.** "Album not found", "No tracks", "Artist not found", "No albums", saving state, confirm on remove **[S]**.
- **Missing.** A per-row file-missing state **[S]**.
- **Issues**
  - **A-U1 · Medium · —.** Actions confirm with a toast ("Added to queue", "Plays next") but there is no Undo. **[S]**

### 4.4 Playlists, playlist detail, smart editor, backup

- **Purpose and actions.** A single list: a Favorites card, a "Playlists" section (+ **New**), a "Smart playlists" section
  (+ **New**), each card with a ⋮ menu (Play, Shuffle, Play next, Add to queue, Rename, Delete). The header has a
  ⬇ **Backup** icon that opens a sheet with Import: *Playlist file* (M3U/M3U8/ZIP), *Spotify / YouTube Music*,
  *Restore backup*, and export **[S]**.
- **States present.** "No playlists yet · Tap New to create one"; "No smart playlists · Rules build them from your
  library"; delete confirmations "This cannot be undone." **[S]**
- **Issues**
  - **A-S2 · Medium · P1.** Backup sits behind an unlabeled download icon in the Playlists header, while backup is not in
    Settings, the same split as desktop. **[S]**

### 4.5 Search

- **Purpose and actions.** A header and a field ("Search tracks, albums, artists"), an IME *Search* key, chips **All ·
  Albums · Artists · Playlists · Tracks**, sectioned results (Albums, Artists, Playlists with "Match all / Match any" for
  smart lists, Tracks) **[S]**.
- **States present.** Idle ("Search your library — Find tracks, albums, artists and playlists."), "Try a different search.",
  per-filter "Nothing in albums matches this search." **[S]**
- **Issues**
  - **A-F1 · Medium · P4.** No autofocus: the user taps the tab, then the field. **[S]**
  - **A-F2 · Medium · P4.** Only type chips; no Liked / Hi-res / format filter, same gap as desktop. **[S]**

### 4.6 Now playing: player, queue, lyrics, audio sheet

- **Purpose and actions.** A full-screen overlay: chevron, "Now playing", **Volume and equalizer** icon, **Track
  actions** ⋮; segmented **Cover · Lyrics · Queue**; title, artist, like; badges (**Bit-perfect** when a USB DAC is
  active, else **Shared output**, plus Hi-res, quality label, Crossfade); a wavy seek bar; transport with Repeat
  (Off / all / one) **[S][R]**. Swipe on the art changes track; drag down closes **[S]**.
- **Queue tab.** "Up next · 3 / 56", and **"N queued manually"** when tracks were inserted by hand (a "hand queue" is
  the user section); long-press drag reorder with an insertion indicator, per-row ✕, trash icon with a **"Clear the whole
  queue? Playback will stop."** confirm; TalkBack "Move up / Move down" actions **[S]**.
- **Lyrics tab.** Source label ("Sidecar LRC · Synced"), **Search online** (LRCLIB, NetEase, KuGou, Lyrics.ovh), "No
  lyrics found" **[S][R]**. **Volume & EQ sheet.** Media volume, DAC hardware volume (with HW ReplayGain readout),
  Parametric EQ, and the Audio controls (ReplayGain, Crossfade, USB DAC) **[S]**.
- **States present.** Loading indicator while the queue window loads, empty, "No artist page for this track" toast, USB
  statuses (Off, No DAC, Permission required, Active, Failed, Unsupported rate) **[S]**.
- **Issues**
  - **A-Q1 · Medium · P2.** The queue is reachable only inside the expanded player (two taps from anywhere); the mini
    bar has no queue entry. **[S]**
  - **A-Q2 · Medium · P2.** Remove is immediate with no undo; clear confirms, so the two destructive queue actions use
    opposite patterns. **[S]**
  - **A-Q3 · Low · P2.** Output status ("Bit-perfect" / "Shared output") is a badge in the player but not on the mini bar
    or elsewhere. **[S][R]**
  - **A-S1 · High · P1.** The same audio controls exist in two places (Settings → Audio and the player sheet), with
    different surrounding context. **[S]**

### 4.7 Settings (Compose)

- **Purpose and actions.** A header "Settings · v1.0.1" and a two-segment control **General | Equalizer** **[S][R]**.
  General is a single scroll of panels in this order: **Library** (MediaStore switch, Scan on startup, folder list, Add
  folder, Rescan or Cancel, scan status), **Appearance**, **Listening history**, **Audio** (open EQ, ReplayGain,
  USB DAC with DSD mode, start-up silence, keep-alive, battery warning, crossfade), **ReplayGain** (auto-scan, scan,
  cancel, rescan all), **Online artwork** (iTunes, Deezer, MusicBrainz chips, *Fetch covers*, *Resync covers*), **Lyrics
  providers** (+ *Fetch lyrics*), **YouTube Music**, **Artist pictures** (provider switches and key fields, *Refresh*),
  **System** (battery optimisation), **About** **[S]**. Equalizer: a parametric editor (**[R]** shows enable switch, graph,
  auto preamp, preamp slider, profile chips).
- **States present.** Scan and fetch status lines; key state labels ("Own key / Free key / Ready / Needs key") **[S]**.
- **States missing.** No settings search; no section index or jump list; no per-setting reset **[S]**.
- **Issues**
  - **A-S1b · High · P1.** Eleven panels in one scroll, with related things apart: *Audio* and *ReplayGain* are separate
    panels with ReplayGain mode in the first and ReplayGain scan in the second; artwork providers and artist pictures are
    separated by *Lyrics* and *YouTube Music*. **[S]**
  - **A-S3 · Medium · P1.** *Equalizer* is a segment while the other audio controls are in General (and again in the
    player sheet). **[S]**

### 4.8 Stats and recap

- **Purpose and actions.** Period chips **Month · Year · Lifetime** with prev/next, KPI cards (Listening time, Plays,
  Tracks, Artists, Albums, Active days), Activity chart, "When you listen", Top tracks / artists / albums, Recently
  played with "See all", "Your listening style", "Sources", and a "Your history" card (Import, Export JSONL/CSV,
  Clear) **[S]**. A recap overlay appears when a month or year is due **[S]**.
- **States present.** "No stats yet"; "No listening history yet" with the explanation of when a listen is recorded
  ("half its length or 4 minutes"); "Listening history is off. Turn it on in Settings…"; clear confirm **[S]**.
- **Issues**
  - **A-T1 · Low · P1.** Same split as desktop: history tools in Stats, on/off in Settings. **[S]**

### 4.9 YouTube Music (disabled by default; parked until P10)

A `YtmScreen`, collection and artist routes, a sign-in screen, a video view in the player, and a settings panel
(quality, video height, autoplay radio) **[S]**. Not audited in depth. It shares the Stats slot in the bottom bar (A-N1).

---

## 5. Cross-cutting findings

| Id | Finding | Sev. | Pain | Evidence |
|---|---|---|---|---|
| X-1 | **No undo anywhere** in either app. Only confirm dialogs ("This cannot be undone."). Queue edits, playlist removals and "Clear all" are immediate. | High | P2 | **[S]** (grep: no undo or snackbar code; Compose uses toasts only) |
| X-2 | **No bulk actions on tracks.** Desktop: no multi-select. Android: multi-select only for delete (albums). | High | P2/P4 | **[S]** |
| X-3 | **Keyboard cannot reach the action catalogue** (§6 T7): 0 of about 20 item-level actions; menus open only by pointer. | High | P3/P4 | **[S]** |
| X-4 | **Two apps, two IAs** (§2.1): Tracks view, search placement, queue entry, Stats availability and back behaviour all differ. | High | P3 | **[O][S]** |
| X-5 | Output state is invisible while browsing on either platform (no chip on the desktop bar, no badge on the Android mini bar). | Medium | P2 | **[O][S]** |
| X-6 | Feature placement is scattered (§2.2); backups and history tools outside Settings. | High | P1 | **[O][S]** |
| X-7 | Artist grouping splits names containing `&`. | High | P4 | **[O]** |
| X-8 | First run has no flow; empty states are inconsistent. | High | — | **[O][S]** |
| X-9 | Two copies of shortcut help; EQ switch in two places; backup import in two places; audio controls in two places (Android). | Medium | P1 | **[O][S]** |
| X-10 | Information that explains a setting is hidden in hover tooltips on desktop. | Medium | P1 | **[O]** |
| X-11 | No filter chips or sort/quality columns for the Tracks list. | High | P4 | **[O]** |
| X-12 | The two destructive library actions (remove album, delete playlist) use confirm dialogs even though both are recoverable (rescan, re-create). | Medium | — | **[S]** |

---

## 6. Step-count baselines (§3.7 metrics table)

**Conventions.** The app is running, the library is populated, and the start page is the library's Albums grid, unless
stated. A *step* is one click, key chord, drag or tap; typing is reported as **type**; a scroll needed to find the control
is reported as **scroll**. Counts come from the affordances and handlers in the source and from the captured frames, not
from a stopwatch. They are the numbers the Flutter targets must equal or beat.

### 6.1 Desktop iced 1.0.0 (the baseline of record)

| # | Task | §3.7 target | **iced 1.0.0 baseline** | Evidence and notes |
|---|---|---|---|---|
| T1 | Play an album from Library | ≤ 2 actions | **1** (hover the card, click the ▶ overlay). **2** via the detail page (click card, click ▶). From another tab add 1 (click Albums). | **[O]** hover ▶ on the card (`iced-28`). Keyboard: none. |
| T2 | Find and play a track by name | `Ctrl+F`, type, `Enter` | **`Ctrl+F` (1) + type + mouse click on the result card (1) = 2 steps + type.** `Enter` does nothing; no result navigation by keyboard. | **[S]** the search `text_input` has no `on_submit`. Clicking a card plays the *result list* from that card. |
| T3a | Add the **current** track to a playlist | ≤ 3 actions | **2**: click the add-to-playlist icon in the bar, click a playlist row. New playlist: icon, "+ New playlist", **type**, Create = 3 + type. | **[O]** `iced-13`. |
| T3b | Add a **selected** track (list row) | ≤ 3 | **2**: right-click the row, click a playlist in the menu (the ⋮ button works the same). | **[O]** `iced-04` and the track menu. |
| T3c | Add **several** tracks | ≤ 3 | **Not possible as a selection.** Album, playlist or artist scope: 2 (context menu on the album). N unrelated tracks: 2 × N. | **[S]** no multi-select. |
| T4a | Remove a queue item | 1 action + undo | **2**: click the queue icon, click ✕ on the row. **No undo.** | **[O]** `iced-12`. |
| T4b | Reorder a queue item | 1 drag, undoable | **Not possible.** | **[S]** no reorder widget in the queue popup or full-player queue. (Reorder exists only in playlists and unnumbered albums: hold + drag, `iced-26`.) |
| T4c | Clear the queue | — | **2**: queue icon, **Clear all**. No confirm, no undo. | **[S]** `ClearQueue` fires directly. |
| T5 | Switch output device or toggle bit-perfect | ≤ 2 from the player-bar chip | **2**: click the (unlabeled) sliders icon, pick an output. Bit-perfect is the choice of a "Direct output · Bit-perfect" device. **There is no bar chip** to click; the full-player pill is not clickable. | **[O]** sound popup; **[S]** pill is a static container. |
| T6 | Change any setting by name | Settings search + ≤ 1 action | **No settings search.** See the sub-table below: 2 steps (setting on the first tab) to 4 (needs a tab switch and a scroll), or the setting is not in Settings. | **[O]** `iced-16`–`iced-19`. |
| T7 | Keyboard coverage of the action catalogue | 100 % | **0 of about 20** catalogue actions (§6.3). The player has 17 key bindings (§6.3). No Tab-order focus on buttons. | **[S]** `app/shortcuts.rs`; custom button widget. |

**T6 detail: starting from the library, how many steps to change a named setting**

| Setting | Where it is | Steps | Notes |
|---|---|---|---|
| Dynamic accent from cover | Settings → General → Appearance (top) | **2** (Settings, toggle) | First card |
| Color scheme | Same | **2** (Settings, choose segment) | |
| Minimize to tray on close | General → Audio & system (third card, below the fold) | **3 + scroll** (Settings, scroll, toggle) | Not in an "Integrations" or "Window" group; also set by the first-close prompt |
| Scan on startup | Settings → Library | **3** (Settings, Library, toggle) | |
| Track listening history / recap pop-ups | Settings → **Library** (second card) | **3** | Unexpected tab |
| LRCLIB lyrics provider | Settings → Online, lower half | **3 + scroll** (Settings, Online, scroll, toggle) | |
| Discogs token | Settings → Online → Online album artwork | **3 + scroll + type** | Key field visibility is a separate toggle |
| ReplayGain mode | **Sound popup** only | **2** (sliders icon, Off/Track/Album) | **Not in Settings**; a user who opens Settings will not find it |
| Crossfade length | **Sound popup** only | **2** (sliders icon, chip) | Same |
| EQ on/off | Sound popup **or** Settings → Equalizer | **2** / **3** | Two places |
| Backup ZIP | **Playlists** page, bottom card | **3 + scroll** (Playlists, scroll, button) | Not in Settings |
| Import / export / clear listening history | **Stats → History** | **3** | Not in Settings |
| GPU preference | Settings → General → Graphics & display | **2–3** (+ restart; no restart button) | |

### 6.2 Android Compose 1.0.1 (compact baseline; **inferred, no device**)

Per the plan, these are the compact baselines WP6.5 measures against. They are derived from the Compose source (**[I]**),
not timed on a phone. The compact targets in `UX_SPEC.md` should be set against them.

| # | Task | Compose 1.0.1 steps **[I]** | Notes |
|---|---|---|---|
| T1 | Play an album | **2**: tap the album, tap Play | Library tab is the start page; no ▶ on the grid card |
| T2 | Find and play a track | **3 + type**: Search tab, tap the field (no autofocus), type, tap a result | IME *Search* key has no extra effect beyond hiding the keyboard (not verified) |
| T3a | Add the **current** track to a playlist | **4**: tap the mini bar (expand), ⋮ Track actions, Add to playlist, pick a playlist | |
| T3b | Add a selected track from a list | **3**: row ⋮, Add to playlist, pick | |
| T3c | Add several tracks | **Album scope**: ⋮, Add to playlist, pick (**3**). A track selection is not possible | multi-select exists only for delete |
| T4a | Remove a queue item | **3**: expand player, Queue tab, ✕. **No undo.** | |
| T4b | Reorder a queue item | **3**: expand, Queue tab, long-press drag | TalkBack Move up / Move down |
| T4c | Clear the queue | **4**: expand, Queue tab, trash icon, confirm | |
| T5 | Toggle bit-perfect (USB DAC) | **3**: expand, Volume & EQ icon, toggle in the sheet. Shared output has no picker. | Or Settings → scroll → Audio → toggle |
| T6 | Change a setting by name | **Settings tab (1) + scroll + control (1)**. The EQ is one more tap (the Equalizer segment). No search. | 11 panels in one scroll |
| T7 | Keyboard coverage | **Not applicable on a phone.** Hardware-keyboard support was not examined. | |

### 6.3 Keyboard inventory behind T7

**Bindings in iced 1.0.0 (`app/shortcuts.rs`, 17 behaviours).**

| Key | Action | | Key | Action |
|---|---|---|---|---|
| `Space` | Play / pause | | `Ctrl+S` | Toggle shuffle |
| `←` / `→` | Previous / next **track** | | `Ctrl+R` | Cycle repeat |
| `Shift+←` / `Shift+→` | Seek −10 s / +10 s | | `Ctrl+F` or `/` | Focus search |
| `↑` / `↓` or `K` / `J` | Volume up / down | | `F5` | Rescan library |
| `M` | Mute | | `F` | Toggle full player |
| `Ctrl+M` | Toggle mini player | | `T` | Toggle lyrics/queue panel in video mode |
| `?` | Shortcuts modal | | `Ctrl+Q` | Quit |
| `Esc` | Close one layer, else go back | | | |

**Missing, in terms of the §3.7 proposals:** `Q` (queue), `L` (lyrics), tab / destination switching, opening Settings,
`Enter` to play and `Shift+Enter` to queue in results, list navigation, context-menu activation, like (no key for the
current track), add to playlist, remove from queue.

**Catalogue actions counted for the 0-of-20 figure (iced context menus, `overlays/context_menu.rs`).** Track: Play next,
Add to queue, Add / Remove favorite, Add to playlist, Remove from playlist, Edit tags. Album: Play next,
Add all to queue, Like all tracks, Edit album tags, Delete album, Add to playlist. Playlist: Play next, Add to queue,
Change cover, Remove cover, Export M3U8, Export ZIP, Delete. Smart: Edit rules, Export, Delete. Artist: Change
artist image, Reset artist image. (Some are shared across item types; the count of distinct actions is about 20. YouTube Music items add Start radio, Go to album / artist, Open in browser and Copy link; not observed.) None
has a keyboard route.

---

## 7. Settings inventory (both apps)

### 7.1 Counting note and corrections to the plan's numbers

- The desktop settings struct (`crates/azurose-core/src/settings.rs` in the desktop tag, `AppSettings`) has **56 typed
  fields plus the `extra` catch-all that holds unknown keys**: 57 counting `extra`.
- The Android struct (`legacy/android/rust/azurose-core/src/settings.rs`) has **42 typed fields plus `extra`**: 43
  counting `extra`.
- The plan's "57 desktop and 43 Android settings fields" (§3.7, Pain point 1) therefore **counts the `extra` bag**.
- Android also stores **six device-local keys inside `extra`**: `AndroidSafTrees`, `AndroidUseMediaStore`,
  `AndroidUsbBitPerfect`, `AndroidUsbDsdMode`, `AndroidUsbWarmupMs`, `AndroidUsbKeepAlive`. They are settings with a UI,
  so the Android user-facing surface is **48 stored keys** (including dead and UI-state keys). The unified core also holds `AndroidKnownVolumeRoots` and
  `AndroidBackupSourceRoots` (device-local, never exported, no UI).
- Android keeps the colour scheme a second time in `SharedPreferences` (`ThemePrefs`) so the theme is known before the
  JSON loads. That is an implementation detail, not a user setting.
- In the unified core the Android 1.0.1 PEQ keys (`EqPreset`, `EqGains`, `PeqEnabled`, `PeqPreampDb`, `PeqAutoPreamp`,
  `PeqActiveProfile`, `PeqBands`) are dropped on load (ADR 0001 C1). They are listed here because Compose 1.0.1 users
  have them.

### 7.2 Desktop settings: 56 typed fields

**Legend.** *Placed* = a group of the §3.7 settings map. *UI state* = listed in §3.7 as state that never appears in
Settings. *Unplaced* = the §3.7 text does not name it; see the open-question id.

| # | JSON key | Where the control is today | §3.7 destination |
|---|---|---|---|
| 1 | `Volume` | Player-bar slider | **Unplaced (Q-S2).** Persisted last volume; a UI-state candidate |
| 2 | `AudioDevice` | Sound popup | Placed: **Audio output** |
| 3 | `LibrarySort` | Sort menu | **UI state** (`library_sort`) |
| 4 | `ReplayGain` | Sound popup only | Placed: **Playback** |
| 5 | `LibraryFolders` | Settings → Library | Placed: **Library** |
| 6 | `MinimizeToTray` | Settings → General **and** the first-close prompt | Placed: **Integrations** |
| 7 | `SidebarVisible` | **None.** No code reads it (a leftover) | **UI state** (`sidebar_visible`); also a dead key (Q-S6) |
| 8 | `ShowTitlebar` | Settings → General → Graphics ("Window control bar") | Placed: **Appearance** (title bar) |
| 9 | `CrossfadeSeconds` | Sound popup only | Placed: **Playback** |
| 10 | `EqEnabled` | Sound popup **and** Settings → Equalizer | Placed: **Equalizer** |
| 11 | `PeqProfile` (active profile with bands) | Settings → Equalizer; sound popup | Placed: **Equalizer** |
| 12 | `PeqProfiles` (saved profiles) | Settings → Equalizer | Placed: **Equalizer** |
| 13 | `WatchFolders` | Settings → Library | Placed: **Library** |
| 14 | `ScanOnStartup` | Settings → Library | Placed: **Library** |
| 15 | `AutoReplayGain` | Settings → General → Audio & system | Placed: **Playback** |
| 16 | `ListeningStats` | Settings → **Library** | Placed: **History & recaps** |
| 17 | `RecapPopups` | Settings → **Library** | Placed: **History & recaps** |
| 18 | `RecapSeenMonth` | None | **UI state** (`recap_seen_*`) |
| 19 | `RecapSeenYear` | None | **UI state** (`recap_seen_*`) |
| 20 | `AccentFromCover` | Settings → General → Appearance | Placed: **Appearance** |
| 21 | `ColorScheme` | Settings → General → Appearance | Placed: **Appearance** |
| 22 | `MiniX` | None (mini window position) | **UI state** (`mini_x/y`) |
| 23 | `MiniY` | None | **UI state** (`mini_x/y`) |
| 24 | `LibraryView` | Top tabs Albums / Tracks / Artists | **UI state** (`library_view`) |
| 25 | `GpuPreference` | Settings → General → Graphics | Placed: **Advanced** |
| 26 | `DisplayBackend` | Settings → General → Graphics | Placed: **Advanced** |
| 27 | `EnableAnimations` | Settings → General → Graphics | Placed: **Appearance** (animations) |
| 28 | `DirectVolumeBridge` | Settings → General → Audio & system | Placed: **Audio output** (volume bridge) |
| 29 | `EnableTray` | Settings → General → Audio & system | Placed: **Integrations** |
| 30 | `EnableDiscordRpc` | Settings → General → Audio & system | Placed: **Integrations** |
| 31 | `DiscordClientId` | **None** (JSON or env `AZUROSE_DISCORD_CLIENT_ID` only) | **Unplaced (Q-S5).** Integrations → Advanced, or leave file-only |
| 32 | `DiscordFetchArtwork` | Settings → General → Audio & system | **Unplaced (Q-S4).** Integrations, or Online sources (it uses the artwork providers) |
| 33 | `ArtworkItunes` | Settings → Online → Online album artwork | Placed: **Online sources** |
| 34 | `ArtworkDeezer` | same | Placed: **Online sources** |
| 35 | `ArtworkMusicbrainz` | same | Placed: **Online sources** |
| 36 | `ArtworkDiscogs` | same | Placed: **Online sources** |
| 37 | `DiscogsToken` | same (key field) | Placed: **Online sources** (Advanced expander) |
| 38 | `ArtistDeezer` | Settings → Online → Artist pictures | Placed: **Online sources** |
| 39 | `ArtistNetease` | same | Placed: **Online sources** |
| 40 | `ArtistTheaudiodb` | same | Placed: **Online sources** |
| 41 | `TheaudiodbKey` | same (key field) | Placed: **Online sources** (Advanced expander) |
| 42 | `ArtistFanart` | same | Placed: **Online sources** |
| 43 | `FanartKey` | same (key field) | Placed: **Online sources** (Advanced expander) |
| 44 | `ArtistDiscogs` | same | Placed: **Online sources** |
| 45 | `LyricsLrclib` | Settings → Online → Lyrics providers | Placed: **Online sources** |
| 46 | `LyricsNetease` | same | Placed: **Online sources** |
| 47 | `LyricsKugou` | same | Placed: **Online sources** |
| 48 | `LyricsOvh` | same | Placed: **Online sources** |
| 49 | `YtmEnabled` | Settings → Online → YouTube Music | **Unplaced (Q-S3).** YTM is "a source" (O-17); the map has no YTM row |
| 50 | `YtmQuality` | same (when enabled) | **Unplaced (Q-S3)** |
| 51 | `YtmAutoplayRadio` | same | **Unplaced (Q-S3)** |
| 52 | `YtmDiscordButton` | same | **Unplaced (Q-S3)** |
| 53 | `YtmConnectBannerDismissed` | None | **UI state** (`*_dismissed`) |
| 54 | `YtmVideoMaxHeight` | Settings → Online → YouTube Music | **Unplaced (Q-S3)** |
| 55 | `YtmVideoPanelHidden` | The `T` key / panel toggle in video mode | **Unplaced (Q-S2).** A persisted toggle, not in the §3.7 UI-state list |
| 56 | `YtmVideoPanelHintShown` | None | **UI state** (`*_hint_shown`) |
| — | `extra` | Unknown keys, preserved on round-trip | Not a setting (compatibility bag) |

**Desktop totals (56).** Placed **38**: Playback 3, Audio output 2, Equalizer 3, Library 3, Appearance 4, Online sources
16, Integrations 3, History & recaps 2, Advanced 2. UI state **9** (`LibrarySort`, `SidebarVisible`, `RecapSeenMonth`,
`RecapSeenYear`, `MiniX`, `MiniY`, `LibraryView`, `YtmConnectBannerDismissed`, `YtmVideoPanelHintShown`). Unplaced **9**
(`Volume`, `DiscordClientId`, `DiscordFetchArtwork`, `YtmEnabled`, `YtmQuality`, `YtmAutoplayRadio`, `YtmDiscordButton`,
`YtmVideoMaxHeight`, `YtmVideoPanelHidden`). The **Backup & restore** and **About** groups of the map contain no setting
fields: they are actions and information (§7.4).

### 7.3 Android settings: 42 typed fields + 6 device-local keys

| # | JSON key | Where the control is (Compose 1.0.1) | §3.7 destination |
|---|---|---|---|
| 1 | `Volume` | System media volume plus the player sheet's media-volume slider | **Unplaced (Q-S2)** |
| 2 | `LibrarySort` | Library header → Sort menu | **UI state** |
| 3 | `ReplayGain` | Settings → Audio **and** the player sheet | Placed: **Playback** |
| 4 | `LibraryFolders` | Not used on Android (folders are SAF trees below); kept for the shared file | Placed: **Library** (see Q-S7) |
| 5 | `CrossfadeSeconds` | Settings → Audio **and** the player sheet (slider 0–12 s) | Placed: **Playback** |
| 6 | `EqEnabled` | Settings → Equalizer switch | Placed: **Equalizer** |
| 7 | `EqPreset` | **None** (no Kotlin reader; legacy graphic EQ) | Dead key; dropped on load by the unified core (ADR 0001 C1) |
| 8 | `EqGains` | **None** | Dead key; same |
| 9 | `PeqEnabled` | Settings → Equalizer | Placed: **Equalizer** (Android PEQ keys dropped on load; the unified core uses `EqEnabled`) |
| 10 | `PeqPreampDb` | Settings → Equalizer (preamp slider) | Placed: **Equalizer** (same note) |
| 11 | `PeqAutoPreamp` | Settings → Equalizer (Auto preamp) | Placed: **Equalizer** (same note) |
| 12 | `PeqActiveProfile` | Settings → Equalizer (profile chips) | Placed: **Equalizer** (same note) |
| 13 | `PeqBands` | Settings → Equalizer | Placed: **Equalizer** (same note) |
| 14 | `PeqProfiles` | Settings → Equalizer | Placed: **Equalizer** (same note) |
| 15 | `ScanOnStartup` | Settings → Library | Placed: **Library** |
| 16 | `AutoReplayGain` | Settings → ReplayGain | Placed: **Playback** |
| 17 | `AccentFromCover` | Settings → Appearance | Placed: **Appearance** |
| 18 | `ColorScheme` | Settings → Appearance (+ `ThemePrefs` mirror) | Placed: **Appearance** |
| 19 | `LibraryView` | Library tab row (Albums / Artists) | **UI state** |
| 20 | `ArtworkItunes` | Settings → Online artwork (chip) | Placed: **Online sources** |
| 21 | `ArtworkDeezer` | same | Placed: **Online sources** |
| 22 | `ArtworkMusicbrainz` | same | Placed: **Online sources** |
| 23 | `DiscogsToken` | Settings → Artist pictures (key field) | Placed: **Online sources** (Advanced) |
| 24 | `ArtistDeezer` | Settings → Artist pictures | Placed: **Online sources** |
| 25 | `ArtistNetease` | same | Placed: **Online sources** |
| 26 | `ArtistTheaudiodb` | same | Placed: **Online sources** |
| 27 | `TheaudiodbKey` | same (key field) | Placed: **Online sources** (Advanced) |
| 28 | `ArtistFanart` | same | Placed: **Online sources** |
| 29 | `FanartKey` | same (key field) | Placed: **Online sources** (Advanced) |
| 30 | `ArtistDiscogs` | same | Placed: **Online sources** |
| 31 | `LyricsLrclib` | Settings → Lyrics providers | Placed: **Online sources** |
| 32 | `LyricsNetease` | same | Placed: **Online sources** |
| 33 | `LyricsKugou` | same | Placed: **Online sources** |
| 34 | `LyricsOvh` | same (lyrics.ovh) | Placed: **Online sources** |
| 35 | `ListeningStats` | Settings → Listening history | Placed: **History & recaps** |
| 36 | `RecapPopups` | Settings → Listening history ("Show recaps") | Placed: **History & recaps** |
| 37 | `RecapSeenMonth` | None | **UI state** |
| 38 | `RecapSeenYear` | None | **UI state** |
| 39 | `YtmEnabled` | Settings → YouTube Music panel | **Unplaced (Q-S3)** |
| 40 | `YtmQuality` | same | **Unplaced (Q-S3)** |
| 41 | `YtmAutoplayRadio` | same | **Unplaced (Q-S3)** |
| 42 | `YtmVideoMaxHeight` | same | **Unplaced (Q-S3)** |
| — | `extra` | Holds the six keys below and unknown keys | Not a setting |
| E1 | `AndroidSafTrees` | Settings → Library (folder list, Add folder) | Placed: **Library** (device-local, never exported) |
| E2 | `AndroidUseMediaStore` | Settings → Library ("MediaStore") | Placed: **Library** (device-local) |
| E3 | `AndroidUsbBitPerfect` | Settings → Audio ("Direct USB DAC") + player sheet | Placed: **Audio output** (USB direct) |
| E4 | `AndroidUsbDsdMode` | same (when USB on): Auto / Native / DoP / PCM | Placed: **Audio output** (DSD) |
| E5 | `AndroidUsbWarmupMs` | same: start-up silence Off … 1 s | Placed: **Audio output** (Advanced) |
| E6 | `AndroidUsbKeepAlive` | same: "Background keep-alive" | Placed: **Audio output** (Advanced) |

**Android fields that exist on desktop but are absent in Compose 1.0.1.** `AudioDevice`, `MinimizeToTray`, `SidebarVisible`,
`ShowTitlebar`, `WatchFolders`, `MiniX/Y`, `GpuPreference`, `DisplayBackend`, `EnableAnimations`, `DirectVolumeBridge`,
`EnableTray`, `EnableDiscordRpc`, `DiscordClientId`, `DiscordFetchArtwork`, `ArtworkDiscogs` (as a bool), `YtmDiscordButton`,
`YtmConnectBannerDismissed`, `YtmVideoPanelHidden`, `YtmVideoPanelHintShown`. Compose has a motion check from the system
power-save and animations settings rather than an `EnableAnimations` switch (**[S]**, `AzuroseShell.kt`).

### 7.4 Controls that are actions, not fields, and where they live

These are settings-like controls with no JSON key. They matter for pain point 1 because users expect to find them in
Settings.

| Control | Desktop | Android | §3.7 group (suggested by the map) |
|---|---|---|---|
| Add folders / Add files / Rescan all | Settings → Library; also top-bar *Add music* menu; `F5` | Settings → Library; Library header ↻ | Library |
| Remove a library folder | Settings → Library | Settings → Library | Library |
| Scan ReplayGain now | Settings → General | Settings → ReplayGain; album menu | Playback |
| Resync local covers; refresh artist pictures; batch fetch lyrics | Settings → Online | Settings → Online artwork, Artist pictures, Lyrics | Online sources |
| EQ profile import / export / save / reset | Settings → Equalizer | Settings → Equalizer | Equalizer |
| Export / import collections ZIP, Merge / Replace | **Playlists** page, bottom card | **Playlists** → Backup sheet | Backup & restore |
| M3U import / export, Spotify / YT Music import | Playlists page buttons and context menus | Backup sheet; playlist ⋮ | Backup & restore |
| Import / export / clear listening history; per-source removal | **Stats → History** | **Stats** → "Your history" | History & recaps |
| Open Stats from Settings | — | Settings → "Open Stats" | (navigation) |
| Battery optimisation (open system screen) | — | Settings → System; USB advanced | Advanced |
| Version, licences | Shortcut modal footer shows "Azurose 1.0.0"; no About page | Settings → About ("Azurose · v1.0.1") | About |
| Keyboard shortcuts | Settings → Shortcuts and the `?` modal | — | About (per the map) |
| First-close "Background play" choice | Modal | — | Integrations |

### 7.5 What the §3.7 settings map does not yet cover

1. **YouTube Music** settings (6 desktop fields, 4 Android fields) have no group (Q-S3).
2. **`Volume`** and **`YtmVideoPanelHidden`** are persisted values with no home (Q-S2).
3. **`DiscordFetchArtwork`** straddles Integrations and Online sources (Q-S4); **`DiscordClientId`** has no UI (Q-S5).
4. **Android device-local keys** (SAF trees, MediaStore, USB DAC) need to be in the map as *Library* and *Audio output*
   entries that appear by capability (§3.7 principle 5). The map names "USB direct and DSD (Android)" but not
   MediaStore or SAF folders.
5. **"Backup & restore"** and **"About"** are groups of actions and information, with no fields. The map says the *Advanced*
   group holds "diagnostics and logs", which exist in neither app today (only `native-error.log` on disk).
6. **Dead or legacy keys** (`SidebarVisible`, `EqPreset`, `EqGains`, the Android PEQ keys) carry no UI and can be kept
   or retired only on the contract side (D-04 / ADR 0001), not in the UX.

---

## 8. Open UX questions for WP4.9

These are **questions for the owner or for WP4.9 to settle**. None is answered here. Where the audit has a fact that
bears on the question, the fact is cited.

**Information architecture and navigation (P3)**
- **Q-N1.** Should *Tracks* be a first-class Library view on compact (Compose 1.0.1 has none; desktop has it as a tab)? The
  §3.7 draft has Albums · Artists · Tracks as in-page tabs.
- **Q-N2.** Is the *Search* destination a page, a top-bar field, or both? Today desktop has both and the tab is not
  highlighted (I-N2); Android has only the tab. Does a destination exist in compact at all if `Ctrl+F` / the top field is
  the entry?
- **Q-N3.** What should *back* do from a top-level destination (return to the previous one, as desktop `Esc` does today, or
  go to Library, as Android does)? (A-N3)
- **Q-N4.** Does Stats stay a destination when YouTube Music (P10) is enabled? (A-N1 shows the current Android clash.)
- **Q-N5.** Should the full player stay a layer that **replaces** the window (desktop today, I-N5) or be a pane or sheet that
  keeps navigation visible? What should the mini-player window become (it has no queue or lyrics today, I-N6)?
- **Q-N6.** Which destinations get keyboard shortcuts, and should the existing bindings (`←`/`→` = previous/next **track**,
  `Shift+←`/`→` = seek) change given the §3.7 keyboard map? (§6.3)

**Queue and now playing (P2)**
- **Q-Q1.** Confirm the O-15 two-section queue: does *Add to queue* append to the user section or to the end of the source
  section (the default in §3.7 is the user section)? Android already shows "N queued manually" (§4.6).
- **Q-Q2.** What does *Clear* clear: the whole queue including the playing track, or only "up next"? Should it keep an Undo
  rather than a confirm (X-1)? Android confirms; desktop does not.
- **Q-Q3.** Is *Save queue as playlist* in scope for 2.0.0? Neither app has it.
- **Q-Q4.** Where does output / bit-perfect status live: a player-bar chip (the §3.7 proposal), the mini bar on compact, or
  both? Should the chip also show a codec/rate (`FLAC 24/96`), and what does it show on a shared output? (I-Q4, A-Q3)
- **Q-Q5.** Are ReplayGain, crossfade and the EQ switch **player controls** (reachable from the player), **settings**, or
  both? Today desktop has them only in the player, Android in both. (§2.2)
- **Q-Q6.** Is reorder by drag the only reorder gesture, or also by keyboard (e.g. move up/down) as TalkBack has on Android?

**Settings (P1)**
- **Q-S1.** Does *Equalizer* remain a page of its own and how does it relate to the player-side EQ switch (two places today)?
- **Q-S2.** Are `Volume` and `YtmVideoPanelHidden` UI state? (Both are persisted and neither is in the §3.7 UI-state list.)
- **Q-S3.** Where do the six desktop / four Android YouTube Music settings go when YTM is "a source" (O-17)?
- **Q-S4.** Is `DiscordFetchArtwork` an Integration or an Online-source setting?
- **Q-S5.** Does `DiscordClientId` get a (hidden or Advanced) control, or stay file-only?
- **Q-S6.** Retire `SidebarVisible` (no reader) and the dead Android keys, or keep them for file compatibility?
- **Q-S7.** `LibraryFolders` is unused on Android (SAF trees are used). Should the map treat folders as one "Library
  sources" list with a platform-specific picker?
- **Q-S8.** Where do **Backup & restore** and **history import/export/clear** live: in Settings (as the §3.7 map says), or
  also reachable from Playlists and Stats where users look for them today? Which of the two import paths for the same ZIP
  (I-P1) survives?
- **Q-S9.** Do "applies on restart" settings (GPU, display backend) stay at all? Is a restart action in scope?
- **Q-S10.** The map's *Advanced* group lists "diagnostics and logs", which exist in neither app. Is that new scope?
- **Q-S11.** About: is *Keyboard shortcuts* in About, in a modal, or both (today both, I-S5)?

**Search and filtering (P4)**
- **Q-F1.** Matching rules: substring only (today), token matching, diacritic folding, or fuzzy? Which fields (album name for
  a track? genre? year? codec? lyrics)? What is the Rust latency target at 100k tracks (the §3.7 target is 50 ms)?
- **Q-F2.** Result layout: cards (today) or dense rows with group headings? What is the group cap, and is there a "show all"?
- **Q-F3.** Keep chips Liked / Hi-res / Lossless / DSD / Recently added as proposed? Is *Hi-res* "above 16/48" for 24/48
  files? Which formats count as Lossless (the seed has FLAC, and M4A may be ALAC or AAC)?
- **Q-F4.** In the Tracks list, which columns exist and which are sortable (album, year, codec, bit depth, rate, added,
  plays)? (I-F1b)
- **Q-F5.** Do recent searches persist, and where (UI state)?
- **Q-D3.** Artist grouping: should `A & B` be one artist or two? Is there an "artist aliases / merge" need? (I-F5, X-7). This is
  a **core data decision**, not only a UX one.

**Cross-cutting**
- **Q-X1.** Undo scope: which actions get Undo (principle 7)? Candidates from the audit: remove from queue, clear queue,
  remove from playlist, delete playlist, remove album from library. Should the two "remove from library" and "delete playlist"
  confirms become undo (X-12)?
- **Q-X2.** Multi-select scope on desktop (tracks, albums, both?) and whether compact gets it (Android has it for delete
  only, X-2).
- **Q-X3.** First run (I-E1): which of the §3.7 proposals is accepted, and what is the empty state for each destination
  (including Artists, I-E2)? Should the four default smart playlists exist on a fresh install (I-E6)?
- **Q-X4.** The action catalogue: should *Delete album / Remove from library* appear in the same list as *Play next* (I-L2)?
- **Q-X5.** What is the compact-width target for each §3.7 metric, given the Compose baselines in §6.2 are inferred rather
  than measured? Does the owner want to supply screenshots or a timed run of Compose 1.0.1?
- **Q-X6.** Light theme and high-contrast were not observed here; are they in the audit scope for WP4.9?

---

## 9. Appendix

### 9.1 Frame index (`docs/ux-audit/`, 1200×800 unless noted)

All frames are from the synthetic library (§0.3). Real device names and the injected error toast are excluded.

| File | Shows |
|---|---|
| `iced-01-library-albums.png` | Albums grid, top bar, player bar (no track loaded) |
| `iced-02-sort-menu.png` | Sort menu |
| `iced-03-add-music-menu.png` | "Add music" menu |
| `iced-04-album-context-menu.png` | Album context menu with playlist list |
| `iced-05-library-tracks.png` | Tracks table (hover row shows ♡ and ⋮) |
| `iced-06-library-artists.png` | Artists grid (note the `Cinder` / `Salt` split) |
| `iced-07-album-detail.png` | Album page |
| `iced-08-album-tag-editor.png` | Album tag editor |
| `iced-09-playlists-overview.png` | Playlists overview |
| `iced-10-smart-playlist-editor.png` | Smart playlist editor |
| `iced-11-search-results.png` | Search results (query `ado`) |
| `iced-12-queue-popup.png` | Queue popup |
| `iced-13-add-to-playlist-popup.png` | Add-to-playlist popup |
| `iced-14-full-player-queue.png` | Full player, "Next in queue" tab |
| `iced-15-full-player-lyrics.png` | Full player, synced lyrics |
| `iced-16-settings-general.png` | Settings → General |
| `iced-17-settings-library.png` | Settings → Library |
| `iced-18-settings-online.png` | Settings → Online |
| `iced-19-settings-equalizer.png` | Settings → Equalizer |
| `iced-20-shortcuts-modal.png` | Keyboard shortcuts modal |
| `iced-21-stats-overview.png` | Stats overview |
| `iced-22-recap-popup.png` | Monthly recap card |
| `iced-23-narrow-900x700.png` | Library at the minimum size, 900×700 |
| `iced-24-first-run-empty.png` | First run, empty library (Albums page, with Add music) |
| `iced-25-lyrics-batch-modal.png` | Batch lyrics fetch modal |
| `iced-26-playlist-drag-reorder.png` | Playlist row lifted during reorder (simulated drag) |
| `iced-27-mini-player.png` | Mini-player window (400×122) |
| `iced-28-album-hover-play.png` | Hover ▶ on a card (T1 evidence) |

The Android README screenshots (`legacy/android/assets/screenshots/{library,now-playing,lyrics,equalizer}.webp`, 720×1503)
were viewed but are **not** copied here: they show real album artwork.

### 9.2 Reproducing the captures

```bash
git worktree add /var/tmp/wp48/azurose-legacy-1.0.0 legacy-desktop-1.0.0     # not /tmp: it was full
CARGO_TARGET_DIR=/var/tmp/wp48/target cargo build -p azurose-app             # run inside that worktree
# seed: ffmpeg-generated library + native-settings.json {LibraryFolders, ScanOnStartup, AudioDevice:"null", providers off}
env -u WAYLAND_DISPLAY EGL_PLATFORM=x11 XDG_SESSION_TYPE=x11 \
    AZUROSE_APPDIR=<scratch> AZUROSE_SHOT=<out> AZUROSE_THEME=material-dark \
    WGPU_BACKEND=vulkan VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json \
    AZUROSE_SHOT_STEPS="lib@3000,sortmenu,dismiss,…" \
    xvfb-run -a -s "-screen 0 1440x900x24" <target>/debug/azurose --no-single-instance
```

Seed content: 56 tracks, 14 albums, 8 artists; see §0.3. The scripts are scratch files under `/var/tmp/wp48/` and are not
tracked.

### 9.3 Harness limits that affect the audit

- `artist` and `search` steps hard-code the key `ado`, hence the synthetic `Ado` artist.
- No step clicks, types or sends `Enter`, so keyboard claims (T2, T7) come from the source.
- Messages are injected directly, so step counts are never read from harness steps.

### 9.4 Source pointers

| Topic | Where |
|---|---|
| Top bar tabs, search field | `crates/azurose-app/src/features/shell/topbar.rs` (in the desktop tag) |
| Player bar | `features/shell/player_bar.rs` |
| Shortcuts | `app/shortcuts.rs` |
| Search index and results | `app/search.rs`, `features/library/search.rs` |
| Queue popup | `overlays/popups.rs` |
| Full player | `features/fullscreen/view.rs` |
| Context menus | `overlays/context_menu.rs` |
| Settings tabs | `features/settings/{general,library,online,equalizer,shortcuts}.rs` |
| Backup card | `features/library/detail_views.rs` (around the "Playlists & backup" section) |
| Stats history tools | `features/stats/mod.rs` |
| Compose navigation and shell | `legacy/android/android/app/src/main/kotlin/dev/okarin/azurose/app/{Navigation,AzuroseShell}.kt` |
| Compose settings, audio | `feature/settings/SettingsScreen.kt`, `feature/nowplaying/AudioPanel.kt` |
| Compose queue and player | `feature/nowplaying/{QueuePanel,NowPlayingScreen,MiniBar,VolumeEqSheet}.kt` |
| Settings structs | `crates/azurose-core/src/settings.rs` (desktop tag), `legacy/android/rust/azurose-core/src/settings.rs` |
