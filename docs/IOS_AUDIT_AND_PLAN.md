# Azurose iOS — Audit & Remediation Plan

Tracking document for the iOS port audit (WP9.1–WP9.7), what has been fixed on the iOS work
branches, and every remaining item before merging into `dev`.

- Related docs: [IOS_SIDELOAD.md](IOS_SIDELOAD.md), [Architect.md](Architect.md),
  [ADR 0002 — Track ID scheme](adr/0002-track-id-scheme.md).

---

## 1. Audit Findings

| Severity | Finding | Status | Notes / Commits |
|---|---|---|---|
| High | A single dropped dismissal callback from `UIDocumentPickerViewController` left the picker permanently locked (`picker_busy`) until app restart; checking `picker.presentingViewController` synchronously right after `present()` also rejected picks hosted via LiveContainer's "Fix File Picker" wrapper (`no_presenter`). | Fixed | `8147100`, `c98ea6e`, `d247f6c`, plus deferred/external presentation fix (`IosDocumentPicker.swift` waits for presentation via watchdog instead of failing synchronously, and supports external proxy modals). |
| High | Folder picker used `allowsMultipleSelection = true` with `[.folder]`, which hides or breaks the Open button on several iOS releases. | Fixed | `d247f6c` (`IosLibraryRoots.pickFolders` now uses single selection `multiple: false`). |
| High | Audio file picker filtered out dynamic UTTypes (greying out `.ogg`, `.opus`, `.wma`, `.dsf`, `.dff` and some `.flac` files) and used `asCopy: true`, stalling large/sideloaded imports inside DocumentsUI. | Fixed | `d247f6c` (`pickFiles` uses `[.audio, .data]` with `asCopy: false`; `IosMusicImport` copies off-main with security scope + `NSFileCoordinator` and direct-copy fallback). |
| High | Folder registration stopped security-scoped access between reading the folder name and creating the bookmark, and rejected readable folders completely if `bookmarkData` failed. | Fixed | `d247f6c` (keeps one continuous security scope, retries `bookmarkData(options: [])`, and keeps session-only access if the folder is readable). |
| High | Cover image, playlist/backup/history/PEQ imports, and all export flows had no iOS document picker. | Fixed | `2ad176b` (routed through `frb_pickers_bridge.dart` → `IosPlatform`). |
| High | iOS tracks were stored under absolute sandbox paths instead of `root:<rootId>/<relPath>` (violating ADR 0002), breaking library/playlist/favourite links after reinstalling an IPA. | Fixed (needs PR review) | `6e00a62` → `1def4d8` (core + engine + Swift `root:` mapping, cover lookup across reinstalls, folder display names, removing a folder drops its tracks). |
| High | App icon on iOS still used the default Flutter template icon. | Fixed | `b4d7cac` (replaced `AppIcon.appiconset` with the Azurose icon). |
| High | Fallback import paths when the iOS document picker misbehaves (welcome-screen file pick and Share → Azurose from Files). | Fixed | `9b678a2`, `8cf95f6` (added "Add files…" on onboarding and `FlutterSceneLifeCycleDelegate` handling for incoming shared audio files). |
| Medium | Slow or offline cloud file providers could stall app launch while restoring saved folder bookmarks. | Fixed | `8147100` (`ensureEngine` waits at most 5 s for initial bookmark restore, then continues in the background). |
| Medium | **Evicted iCloud / cloud-provider files trigger synchronous downloads during library scan, making the scan appear hung.** | **Open** | See §2.1 below. |
| Medium | **Lost folder access (`lostRoots`) is logged but not surfaced in the UI.** (Removing a folder and dropping its tracks is done.) | **Open** | See §2.2 below. |
| Low | `.aif` and unsupported extensions (e.g. `.m4b`) were copied into `Documents/` without showing up in the library. | Fixed | `8147100` (`.aif` normalized to `.aiff`; unsupported extensions skipped and reported). |
| Low | Subpage `AppBar` titles centered on iOS instead of aligning left like Android/Compose. | Fixed | `dc73f7a` (`appBarTheme: const AppBarTheme(centerTitle: false)`). |
| Low | **iOS launch screen (`LaunchScreen.storyboard`) is still the default blank white screen.** | **Open** | See §2.3 below. |

---

## 2. Remaining Work (Not Yet Fixed)

### 2.1 Evicted iCloud / Cloud-Provider Files During Scan
- **Problem:** When a user picks a folder backed by iCloud Drive or another remote file provider,
  files that are not downloaded locally (`.icloud` placeholders or ubiquitous items with
  `ubiquitousItemDownloadingStatus != .current`) can trigger blocking downloads while the Rust
  directory walker reads metadata/tags. On a large cloud folder this looks like a hang.
- **Target fix:**
  - Detect evicted/non-local items before reading tags, or skip/defer them cleanly with a clear
    user notice instead of blocking the scan thread indefinitely.
  - Ensure `Documents/` local files and already-downloaded cloud files scan immediately without
    waiting on evicted siblings.

### 2.2 Surface Lost Folder Access in the UI
- **Problem:** `IosLibraryRoots` already tracks `lostRoots` when a saved security-scoped bookmark
  fails to resolve at launch (so re-picking the same folder can reclaim its `rootId` and keep
  favourites/playlists intact), and logs it to `azurose-ios-log.txt`, but the user sees no UI
  prompt explaining why a folder's tracks are unavailable.
- **Target fix:**
  - Expose lost/unavailable root IDs from the Swift plugin to Dart (e.g. via `dev.okarin.azurose/platform`).
  - Show a concise status badge or action row in **Settings → Library** next to affected folders
    offering **Reconnect / Choose folder…** so the user can re-grant access in one tap.

### 2.3 iOS Launch Screen Branding
- **Problem:** `app/ios/Runner/Base.lproj/LaunchScreen.storyboard` is still the stock blank Flutter
  launch screen.
- **Target fix:** Update `LaunchScreen.storyboard` / `LaunchImage.imageset` to display the Azurose
  mark cleanly on light and dark backgrounds.

### 2.4 Automated Swift Tests in CI
- **Problem:** Swift picker/roots/import logic is currently verified locally via Linux Swift
  type-checking + UIKit stubs and only compiled for real iOS inside the `ipa` job. There are no
  automated Swift unit tests running in `.github/workflows/ios.yml`.
- **Target fix:** Add unit tests under `app/ios/RunnerTests/` (or a SwiftPM test target for pure
  logic such as `IosMusicImport`, `IosDiagnostics.describeSigning`, and root-ID settlement) and
  run them in `.github/workflows/ios.yml`.

### 2.5 Cross-Review & PR Coordination
- **Cross-review:** Per `AGENTS.md`, run a read-only cross-model review on the full iOS diff before
  merging into `dev`.
- **Engine review:** The `root:` track-ID work (`6e00a62` → `1def4d8`) modifies `azurose-core`,
  `azurose-engine`, and `azurose-bridge`; coordinate review with the engine owner before opening/merging
  the PR into `dev`.

### 2.6 On-Device Verification Checklist (Real iPhone)
Static analysis and Linux simulations cannot verify iOS sandbox/audio behavior. Verify on a physical
iPhone after sideloading the latest unsigned IPA:

- [ ] **Onboarding → Choose folder…**: picker opens, Open button is visible, selected folder scans
      and tracks appear in Library.
- [ ] **Onboarding / Library / Settings → Add files…**: `.flac`, `.mp3`, `.m4a`, `.wav`, `.aiff`
      (and non-standard audio extensions) are selectable, copy into `Documents/`, and scan.
- [ ] **Files app → Share → Azurose**: works both when the app is closed and when already running;
      original file in Files is not moved or deleted.
- [ ] **Reinstall over existing IPA (do not uninstall first)**: library, favourites, playlists, and
      covers survive the upgrade via `root:` IDs.
- [ ] **Folder removal**: removing a picked folder in Settings → Library drops its tracks; the
      built-in Azurose folder cannot be removed.
- [ ] **Diagnostics**: if any picker fails, confirm the error code is shown inline/in snackbar and
      **Settings → Library → Copy import log** copies `azurose-ios-log.txt` (including the
      `signing:` line verifying whether the provisioning profile matches the bundle ID).
- [ ] **Playback & audio session**: background playback with screen locked, Lock Screen / Control
      Center Now Playing controls, gapless transitions, parametric EQ, phone call / Siri
      interruption pause & resume, and Bluetooth/headphone disconnect pause.
- [ ] **UI parity with latest `dev`**: Library header (Search / Refresh / Sort), bottom bar
      (`Library / Playlists / Stats / Settings`, YTM hidden), left-aligned subpage titles, mini
      player, and floating scan/missing notices.

---

## 3. Execution Plan

- [x] Sync iOS branch with latest `origin/dev` (`67b8712` UI polish) and left-align iOS subpage titles (`7964d3c`, `dc73f7a`).
- [x] Harden iOS document picker, folder selection, file import, bookmark fallback, and in-app log copy (`8147100` → `d247f6c`).
- [x] Implement ADR 0002 `root:<rootId>/<relPath>` track IDs, cover lookup across reinstalls, and folder removal (`6e00a62` → `1def4d8`).
- [x] Add iOS Azurose app icon, onboarding "Add files…", and Share → Azurose (`b4d7cac`, `9b678a2`, `8cf95f6`).
- [ ] Test latest IPA on a physical iPhone; if picker issues persist, inspect the copied `azurose-ios-log.txt` (especially `signing:` and picker error codes).
- [ ] Implement §2.1 (evicted iCloud files) and §2.2 (lost folder access UI notice).
- [ ] Implement §2.3 (launch screen) and §2.4 (Swift tests in CI).
- [ ] Run cross-model review and coordinate PR into `dev` (including engine review for `root:` IDs).
