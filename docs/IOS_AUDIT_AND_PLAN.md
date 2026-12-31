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
| Medium | Evicted iCloud / cloud-provider files triggered synchronous downloads during library scan, making the scan appear hung. | Fixed | `azurose-core` (`scanner/source/dirs.rs`) skips `.icloud` placeholders and `SF_DATALESS` APFS/FileProvider files via `libc::lstat` on iOS/macOS. |
| Medium | Lost folder access (`lostRoots`) was logged but not surfaced in the UI. | Fixed | Exposed `iosLostRoots` on `dev.okarin.azurose/platform`; Settings → Library flags affected folders and offers a one-tap **Reconnect** button. |
| Low | `.aif` and unsupported extensions (e.g. `.m4b`) were copied into `Documents/` without showing up in the library. | Fixed | `8147100` (`.aif` normalized to `.aiff`; unsupported extensions skipped and reported). |
| Low | Subpage `AppBar` titles centered on iOS instead of aligning left like Android/Compose. | Fixed | `dc73f7a` (`appBarTheme: const AppBarTheme(centerTitle: false)`). |
| Low | iOS launch screen (`LaunchScreen.storyboard`) was the default blank white screen. | Fixed | Updated `LaunchScreen.storyboard` (adaptive `systemBackgroundColor`) and generated 1x/2x/3x rounded Azurose `LaunchImage` PNGs. |
| Parity | YouTube Music (streaming, embedded `WKWebView` sign-in, library/history sync, Music Video via `FlutterTexture`, 32-band PEQ on streams, background video auto-pause) was disabled on iOS. | Fixed | Enabled `ytm` in `azurose-bridge` on iOS (kept **off by default** with an explicit user-responsibility warning dialog when enabled), added `IosYtmSignIn`, `IosGooglevideoLoader`, `IosStreamPlayer` (with background video detach/foreground re-sync), `IosStreamPeqTap` (`MTAudioProcessingTap` RBJ biquad 32-band PEQ), `IosVideoTextureChannel`, and iOS MP4/AAC/H.264 format selection in `azurose-online`. |
| Parity | DSD (`.dsf`/`.dff`) and Ogg Vorbis (`.ogg`/`.oga`) were unplayable on iOS (CoreAudio lacks decoders). | Fixed | Added UniFFI `IosPcmDecoder` (`azurose-core::dsd_pcm` + `symphonia`) and `IosRustPcmPump` streaming float32 PCM through `AVAudioEngine` (PEQ, ReplayGain, volume, crossfade, route recovery). |
| Parity | Lock Screen / Control Center lacked Repeat & Shuffle commands and missed delayed YTM artwork; copying files into `Files → Azurose` required manual Refresh. | Fixed | Added `changeRepeatModeCommand`, `changeShuffleModeCommand` and YTM cover retry in `IosNowPlaying.swift`; added lightweight foreground `Documents/` change fingerprint auto-rescan in `IosLibraryRoots.swift` + `AzurosePlatformPlugin.swift`. |
| Parity | Ogg Vorbis and DSD tracks had a gap at every track change on iOS; only CoreAudio files were gapless. | Fixed | The next track, from a file or from `IosPcmDecoder`, is queued on the same `AVAudioPlayerNode` (`AzuroseIosBackend+TrackPayload.swift`, `+QueueControl.swift`); `IosPcmDecoder.continue_from` keeps the DSD filter state across the join. Tracks with different sample rates or channel counts still change with a short gap. Simulated off-device only; the iPhone check is in §2.2. |
| Parity | Opus files played on Android but were greyed out on iOS, and the in-process ReplayGain scan could not read them. | Fixed | `azurose-core::opus` adds the pure-Rust `symphonia-opus` decoder to Symphonia. `IosPcmDecoder` and `replaygain::decode` both use it, so Opus gets gapless, exact seeking, PEQ, crossfade and ReplayGain like Ogg Vorbis. Surround files are mixed down to stereo. |
| Performance | YouTube Music tracks started slowly on iOS: each range had to download completely before `AVPlayer` received any of it. | Fixed | `IosGooglevideoLoader` hands bytes over as they arrive, shares one connection between the probe and the first data request, and starts preloading on cold load. The iPhone check is in §2.2. |
| Tooling | No automated Swift unit tests ran in `.github/workflows/ios.yml`. | Fixed | Added `tools/ios/test-swift-logic.sh` covering `IosDiagnostics.describeSigning`, `IosMusicImport`, `IosYtmSignInPolicy`, `IosGooglevideoLoader`, and `IosStreamPeqProcessor` RBJ biquad math, wired into `ios.yml`. |

---

## 2. Remaining Work (On-Device Verification & Review)

Items §2.1–§2.4 (evicted iCloud skip, `lostRoots` UI notice, Azurose launch screen, Swift logic tests in CI) plus full iOS feature parity (opt-in YouTube Music with user-responsibility warning, Music Video texture, and DSD/Ogg Vorbis Rust PCM decoding) have been implemented on `p9/ios-full-parity`.

### 2.1 Android ↔ iOS Parity Boundaries
Everything shared across the Flutter app and Rust engine (Library, Playlists, Smart Playlists, Stats & Recaps, Search, Lyrics, Tag Editor, in-process ReplayGain 2.0 scan & write, 32-band PEQ on local & YTM streams, Crossfade across all supported formats, Gapless, Backup/Restore ZIP, Dynamic Color, YouTube Music opt-in + Music Video, DSD/Ogg/Opus decoding, Lock Screen/Control Center controls, and foreground auto-rescan) is now at parity. The remaining differences are Apple platform limits:
- **Direct USBFS / bit-perfect DAC driver (`azurose-usb`):** iOS does not expose raw USBFS endpoints to third-party apps; Azurose requests `AVAudioSession.setPreferredSampleRate(fileRate)` for external USB-C/Lightning DACs instead.
- **CarPlay Audio browse UI (`MediaLibraryService` / Android Auto):** Apple requires a paid Developer Program CarPlay Audio entitlement unavailable to free-Apple-ID sideloaded IPAs. Lock Screen, Control Center, and Bluetooth AVRCP controls (Play/Pause, Next/Prev, Seek, Repeat, Shuffle, Artwork) work on every device.
- **APE / WavPack / Musepack** are not a parity gap: the shared scanner (`AUDIO_EXTENSIONS`) does not list them on any platform.

### 2.2 Cross-Review & PR Coordination
- **Cross-review:** Per `AGENTS.md`, run a read-only cross-model review on the full iOS parity diff before
  merging into `dev`.
- **Engine/Online review:** Coordinate review with the owner/Okarin for the `azurose-core`, `azurose-online`,
  and `azurose-bridge` changes (`SF_DATALESS`, iOS MP4 format filter, `IosPcmDecoder`).

### 2.2 On-Device Verification Checklist (Real iPhone)
Static analysis and Linux simulations cannot verify iOS sandbox/audio/WebKit behavior. Verify on a physical
iPhone after sideloading the latest unsigned IPA:

- [ ] **Onboarding → Choose folder…**: picker opens, Open button is visible, selected folder scans
      and tracks appear in Library.
- [ ] **Onboarding / Library / Settings → Add files…**: `.flac`, `.mp3`, `.m4a`, `.wav`, `.aiff`,
      `.ogg`, `.dsf`, `.dff` are selectable, copy into `Documents/`, and scan.
- [ ] **Files app → Share → Azurose**: works both when the app is closed and when already running;
      original file in Files is not moved or deleted.
- [ ] **Reinstall over existing IPA (do not uninstall first)**: library, favourites, playlists, and
      covers survive the upgrade via `root:` IDs; expired bookmarks show a warning + **Reconnect**
      in Settings → Library.
- [ ] **Folder removal**: removing a picked folder in Settings → Library drops its tracks; the
      built-in Azurose folder cannot be removed.
- [ ] **Diagnostics**: if any picker fails, confirm the error code is shown inline/in snackbar and
      **Settings → Library → Copy import log** copies `azurose-ios-log.txt`.
- [ ] **Playback & audio session**: background playback with screen locked, Lock Screen / Control
      Center Now Playing controls, gapless transitions, parametric EQ, DSD/Ogg playback + seeking
      + headphone disconnect recovery, phone call / Siri interruption pause & resume.
- [ ] **YouTube Music (opt-in)**: starts OFF by default; enabling in Settings → Online shows the
      responsibility disclaimer dialog; in-app Google `WKWebView` sign-in captures session cookies;
      AAC audio streaming and Cover/Video toggle (`FlutterTexture`) play and sync cleanly.
- [ ] **Launch screen & UI parity**: Azurose launch icon renders cleanly on light/dark themes,
      left-aligned subpage titles, mini player, and floating scan/missing notices.

---

## 3. Execution Plan

- [x] Sync iOS branch with latest `origin/dev` (`67b8712` UI polish) and left-align iOS subpage titles (`7964d3c`, `dc73f7a`).
- [x] Harden iOS document picker, folder selection, file import, bookmark fallback, and in-app log copy (`8147100` → `d247f6c`).
- [x] Implement ADR 0002 `root:<rootId>/<relPath>` track IDs, cover lookup across reinstalls, and folder removal (`6e00a62` → `1def4d8`).
- [x] Add iOS Azurose app icon, onboarding "Add files…", and Share → Azurose (`b4d7cac`, `9b678a2`, `8cf95f6`).
- [x] Fix LiveContainer deferred/proxy presentation (`e511ca7`) and merge into `dev` (`86eb9aa`).
- [x] Implement evicted iCloud skip (`SF_DATALESS`), `iosLostRoots` Reconnect UI, Azurose LaunchScreen, and Swift logic tests in CI (`p9/ios-full-parity`).
- [x] Implement opt-in YouTube Music (default-off with responsibility warning), Music Video (`FlutterTexture`), and Rust PCM decoding for DSD/Ogg Vorbis (`p9/ios-full-parity`).
- [ ] Test latest IPA on a physical iPhone (checklist §2.2).
- [ ] Run cross-model review and merge PR into `dev`.
