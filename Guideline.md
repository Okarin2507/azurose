# Azurose for Android — Contributor & Agent Guideline

> Fast-onboarding reference and quick-research index for human contributors and AI coding agents.
> For the full system design and diagrams, see [`docs/Architect.md`](docs/Architect.md). For what
> differs from the desktop build and where each shared feature lives there, see
> [`docs/Parity.md`](docs/Parity.md).

---

## 1. Quick Mental Model

Azurose for Android is a **Kotlin / Jetpack Compose (Material 3 Expressive)** app with a
**Media3 / ExoPlayer** media service on top of a **Rust core** reached through **UniFFI**. It is the
companion of Azurose for Linux (`Okarin2507/azurose`) and shares its data formats and backup ZIP.

| Part | Owns | Must not |
|---|---|---|
| `android/app` (Kotlin) | UI, media service and players, audio processors, USB device access, MediaStore/SAF, every HTTP request, the YouTube Music sign-in and JS decipher sandbox. | Parse library formats, keep its own queue, or write Rust-owned files. |
| `rust/azurose-core` | Library, scanner, collections, queue, settings, listens, backup, lyrics, PEQ, R128, DSD, YouTube Music parsers, `ui_scheme`. | Use Android types or the network. |
| `rust/azurose-ffi` | Coarse UniFFI API: `AzuroseEngine`, `PlayerEngine`, `UsbAudioDriver`, pure helpers. | Per-row calls. |
| `rust/azurose-usb` | Userspace UAC1/UAC2 driver over `usbdevfs`. | — |

---

## 2. Non-Negotiable Invariants

1. **Never call the engine from composition or the main thread.** FFI calls block; run them
   through `UiEnv.io`, a view model, or the service executor.
2. **Rust owns the queue.** ExoPlayer holds only `[previous, current, next]`; every change goes
   `PlaybackClient → AzuroseMediaService → PlaybackCoordinator → PlayerEngine`, and state comes
   back through `PlaybackHub`.
3. **`Track.id` is the absolute file path** (or a SAF path-shaped id). It keys playlists,
   favorites, stats, sessions, listens and backups. YouTube Music items use `ytm:<videoId>` and
   never enter collections, play counts or the saved session.
4. **Preserve the desktop contracts.** `ui_scheme.rs` and its golden test stay identical with
   Azurose for Linux; settings keys are PascalCase and never renamed (unknown keys round-trip);
   `library.json` and `native-collections.json` are camelCase; backup entry names
   (`native_pl_*`, `c_<hex>.*`) and `CoverPaths::hash_name` don't change.
5. **Preserve archive security boundaries.** Keep entry-count, size and ratio limits,
   path-traversal rejection and track-id remapping in the backup import.
6. **Cookies stay local.** YouTube Music cookies live only in `noBackupFilesDir/ytm/`, never in a
   backup ZIP, log, exception message, `toString()` or crash report.
7. **Direct USB stays bit-perfect.** No PEQ, software ReplayGain or resampling on that path.
8. **One writer for `listens/`.** Every write goes through the Rust `ListenHistory` worker.
9. **Keep both codebases in step.** When a shared feature changes (settings, backup, listens,
   lyrics, YouTube Music parsing, recap math), make the same change in Azurose for Linux or record
   the difference in `docs/Parity.md`. Port with the desktop's function names.
10. **Release naming.** Always `Azurose X.Y.Z`. Never delete a published `v*` tag: the
    versionCode is derived from the tag list.
11. **Keep docs synchronized.** A change to module boundaries, the FFI surface, playback, stored
    data or a user-facing feature updates `docs/Architect.md` (and this file, `docs/Parity.md`
    or `README.md` when relevant) in the same commit.

---

## 3. Quick-Research Index (Where to Look)

Paths under `android/app/src/main/kotlin/dev/okarin/azurose/` unless they start with `rust/`.

| Area / Task | Start Here |
|---|---|
| **App start, tabs, navigation** | `app/{AzuroseApp,MainActivity,AzuroseShell,Navigation,UiEnv}.kt` |
| **Transport, queue, crossfade** | `playback/{PlaybackClient,AzuroseMediaService,PlaybackCoordinator,WindowReconciler,CrossfadeFsm}.kt` → `rust/azurose-ffi/src/player.rs` → `rust/azurose-core/src/playback/` |
| **EQ and ReplayGain** | `playback/dsp/`, `feature/settings/EqualizerPanel.kt`, `rust/azurose-core/src/peq.rs`, `rust/azurose-ffi/src/audio_fx.rs` |
| **Direct USB DAC** | `playback/usb/`, `rust/azurose-usb/`, `rust/azurose-ffi/src/usb_audio.rs` |
| **DSD** | `playback/dsd/`, `rust/azurose-core/src/{dsd_file,dsd_pcm}.rs` |
| **Library scan, tags, ReplayGain scan** | `data/library/`, `rust/azurose-core/src/scanner/`, `rust/azurose-ffi/src/{engine/,tags_api.rs}` |
| **Playlists, smart rules, backup ZIP** | `feature/playlists/`, `data/backup/`, `rust/azurose-ffi/src/{collections_api,backup_api}.rs`, `rust/azurose-core/src/{collections.rs,smart.rs,backup/}` |
| **Listening history, Stats, recaps** | `feature/stats/`, `rust/azurose-ffi/src/listens_api.rs`, `rust/azurose-core/src/listens/` |
| **Lyrics** | `feature/nowplaying/LyricsPanel.kt`, `online/lyrics/`, `rust/azurose-ffi/src/lyrics_api.rs` |
| **Covers and artist pictures** | `online/artwork/`, `ui/components/Cover.kt`, `rust/azurose-core/src/{covers/,artist_images.rs}` |
| **YouTube Music: screens** | `feature/ytm/{YtmScreen,YtmDetailScreens,YtmComponents,YtmSignIn,YtmViewModel,YtmSettingsPanel}.kt` |
| **YouTube Music: network, sign-in, streams** | `online/ytm/{InnertubeClient,YtmRepository,YtmAuthStore,YtmLoginActivity,YtmCookieImport,YtmShareImportActivity,YtmStreamResolver,YtmDecipher}.kt`, `playback/YtmDataSource.kt` |
| **YouTube Music: parsing** | `rust/azurose-core/src/ytm/{parse,player,decipher,auth,music_video}.rs`, `rust/azurose-ffi/src/ytm_api.rs` |
| **Now Playing, mini bar, queue, music video** | `feature/nowplaying/` |
| **Settings** | `feature/settings/SettingsScreen.kt` (+ panels from features), `rust/azurose-core/src/settings.rs` |
| **Theme, tokens, motion, icons** | `ui/theme/`, `ui/motion/`, `ui/icons/AppIcons.kt` |
| **Shared UI pieces** | `ui/components/` (`Hint`, `HintIconButton`, `TrackRow`, `ScreenHeader`, dialogs, buttons) |

---

## 4. UI / UX Standards

- **Material 3 Expressive only.** Use `MaterialTheme` colours and the tokens in `ui/theme/Tokens.kt`
  (`Space`, `Dimens`); never hardcode colours or dp values that a token covers. Motion comes from
  `MaterialTheme.motionScheme`, which snaps when animations are off or Battery Saver is on.
- **Every icon-only control explains itself.** Use `HintIconButton(icon, label, onClick)`: the label
  is both the TalkBack name and the long-press tooltip. Wrap any other unlabeled control in `Hint`.
- **Every setting has a caption.** Use `ToggleRow(label, checked, onChange, caption = …)`, or
  `SettingLabel` + `Caption`: one short sentence saying what changes for the listener, not how it
  is implemented.
- **Adding a setting:** add the field to `rust/azurose-core/src/settings.rs` (PascalCase key,
  lenient parse, default), expose it in the FFI settings snapshot and setter, then add the row in
  the feature's panel. If the desktop has the same setting, reuse its key and values exactly.
- **Adding a screen:** create `feature/<name>/`, add a `Route` (and its `encodeRoute` /
  `decodeRoute` case) in `app/Navigation.kt`, and render it in `AzuroseShell`.

---

## 5. Standard Verification Workflow

```bash
./scripts/build-rust.sh                        # after any Rust change: .so + Kotlin bindings
cd rust && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd android && ./gradlew lintDebug testDebugUnitTest assembleDebug
./scripts/verify-all.sh                        # everything above + release, R8, signing checks
```

On a device (ADB):

```bash
./scripts/device-test.sh install               # debug build as "Azurose Dev", keeps app data
cd android && ./gradlew assembleBenchmark      # release code, debug key, installs over Azurose Dev
./scripts/device-test.sh tour                  # screenshot tour
```

Work rules: don't commit or push unless asked; commits carry no AI attribution lines.
