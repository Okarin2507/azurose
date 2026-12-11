# Azurose for Android — Architecture

> **Scope:** Azurose for Android 1.0.0 (`dev.okarin.azurose`).
> For contributor rules and a file index, see [`Guideline.md`](../Guideline.md). For what differs
> from the desktop build and how the two codebases map onto each other, see [`Parity.md`](Parity.md).
> Update this document in the same change as any edit to module boundaries, the Kotlin ↔ Rust
> surface, the playback pipeline or stored data.

---

## 0. In one minute

Azurose is two halves that talk through one bridge:

- **Kotlin** (`android/app`) does everything Android-shaped: the screens, the media service that
  keeps music playing with the screen off, storage permissions, USB device access and every
  network request.
- **Rust** (`rust/`) does everything that should behave the same as Azurose for Linux: the
  library and its scanner, playlists, the play queue, settings, listening history, backups,
  lyrics parsing, EQ math, DSD decoding, the USB audio driver, and parsing YouTube Music
  responses.
- **UniFFI** generates the Kotlin bindings. Calls are coarse: one call returns a whole, already
  sorted snapshot, so the UI never crosses the bridge per list row.

Because the Rust core owns the data formats, a backup ZIP made on a phone restores on the desktop
and the other way round.

---

## 1. System overview

```mermaid
flowchart TB
    subgraph KT["android/app (Kotlin)"]
        UI["app/ + feature/*<br/>Compose UI, ViewModels"]
        SVC["playback/<br/>AzuroseMediaService · PlaybackCoordinator<br/>ExoPlayer ×2 · DSP · DSD · USB sink"]
        DATA["data/<br/>MediaStore · SAF · tag write-back · backup files"]
        NET["online/<br/>lyrics · artwork · playlists · YouTube Music (HTTP, sign-in, decipher)"]
    end
    subgraph RS["rust/ (Cargo workspace)"]
        FFI["azurose-ffi<br/>AzuroseEngine · PlayerEngine · UsbAudioDriver · pure helpers"]
        CORE["azurose-core<br/>library · scanner · collections · queue · settings · listens<br/>backup · lyrics · PEQ · R128 · DSD · ytm parsers · ui_scheme"]
        USB["azurose-usb<br/>UAC1/UAC2 over usbdevfs"]
    end
    UI --> FFI
    SVC --> FFI
    DATA --> FFI
    NET --> FFI
    FFI --> CORE
    FFI --> USB
```

| Module | Owns | Must not |
|---|---|---|
| `android/app` | Compose UI, Media3 service and players, audio processors, USB DAC control, MediaStore/SAF access, permissions, all HTTP (OkHttp), the JavaScript sandbox for YouTube stream deciphering. | Parse library formats or keep its own copy of the queue. |
| `rust/azurose-core` | Pure logic and on-disk formats. Stores data under the app dir set at startup (`Context.filesDir`). | Use Android types or the network. |
| `rust/azurose-ffi` | The UniFFI surface (`libazurose_ffi.so`, namespace `azurose_ffi`). | Expose fine-grained per-row calls. |
| `rust/azurose-usb` | Bit-perfect USB Audio Class 1.0/2.0 streaming: descriptors, clock control, isochronous URBs, feedback, DoP/native DSD. | — |
| `rust/uniffi-bindgen` | Local binding generator used by `scripts/build-rust.sh`. | — |

---

## 2. Kotlin layout (`android/app/src/main/kotlin/dev/okarin/azurose`)

Feature-based packages, mirroring the desktop's `features/`, `ui/`, `theme/`, `motion/` split:

```text
app/            AzuroseApp, MainActivity, AzuroseShell (tabs + mini bar + player), Navigation
                (tabs, per-tab route stacks), UiEnv (engine, view models, nav, io runner), permissions
feature/
  library/      Library tab, album and artist pages, LibraryViewModel (settings live here too)
  playlists/    Playlists tab, playlist page, smart-playlist editor, backup and import sheets
  search/       Local search
  stats/        Stats tab, charts, monthly recap card and yearly story
  ytm/          YouTube Music tab, album/playlist/artist pages, sign-in sheet, YtmViewModel, settings panel
  nowplaying/   Mini bar, full-screen player, queue, lyrics, seek bar, volume/EQ sheet, music video
  settings/     Settings screen, parametric EQ editor, shared setting rows
  tageditor/    Tag editor and its view model
ui/
  components/   Shared building blocks: covers, track rows, headers, dialogs, Hint / HintIconButton
  theme/        Material 3 Expressive theme, tokens (4 dp grid), ThemeResolver
  motion/       Entrances, screen transitions, power-aware animation gating
  icons/        Material Symbols Rounded as ImageVectors
playback/       Media service, session player, coordinator, window reconciler, crossfade, data sources
  dsp/ dsd/ usb/  EQ and ReplayGain processors; DSF/DFF extractors and decoder; Direct USB
data/
  library/      MediaStore and SAF sources, scanner driver, tag write-back, ReplayGain scanner
  backup/       Backup ZIP, playlist files, listening-history import files
online/
  artwork/ lyrics/ playlist/   Online lookups (ported from the desktop's azurose-linux)
  ytm/          Innertube client, sign-in, stream resolver, decipher, repository
```

---

## 3. Process and threading

| Component | Thread / lifetime |
|---|---|
| `AzuroseApp` | Creates one `AzuroseEngine(filesDir)` and one `PlayerEngine` lazily, warms them up on a background thread, initialises `Ytm`, sweeps stale temp files (> 24 h). |
| `MainActivity` | Reads the cached colour scheme (`ThemePrefs`) so the first frame has the right polarity, then shows `AzuroseShell`. |
| Compose | Main thread. Engine calls are blocking FFI calls: screens run them through `UiEnv.io` or a view model, never in composition. |
| `AzuroseMediaService` | Foreground `MediaLibraryService` (type `mediaPlayback`). Owns the players and `PlaybackCoordinator`; a single-thread executor runs disk/FFI work in order. |
| `PlaybackCoordinator` | Main thread only. Its coroutine scope (Autoplay Radio) is cancelled on release. |
| YouTube Music | `YtmRepository` runs blocking HTTP with `runInterruptible(Dispatchers.IO)`. `YtmDataSource` reads streams on ExoPlayer's loader threads. `YtmDecipher` is synchronised and owns one JavaScript sandbox process, closed after 3 minutes idle. |
| USB | `UsbDacController` has a serial executor for EP0 control transfers; `azurose-usb` runs a real-time isochronous thread fed by a lock-free SPSC ring. |
| Scans | Blocking Rust scan on a worker thread; progress through the `ScanProgressListener` callback. |
| Listening history | One Rust worker thread (`listens::ListenHistory`) owns every write to `listens/`: appends, imports, clears, backup merges. The UI and the service share one `AzuroseEngine`, so there is one writer per process. |

---

## 4. Kotlin ↔ Rust surface (`rust/azurose-ffi`)

| Object / module | Covers |
|---|---|
| `AzuroseEngine` (`engine/`) | Library snapshot and details, search, scanning, album deletion, cover dedup, collections, settings (incl. `set_ytm_settings`), stats. Opens SAF documents through the Kotlin `UriOpener` callback. |
| `PlayerEngine` (`player.rs`) | The play queue (order, shuffle, hand-queued line, repeat), play counting, listen recording, session save/restore; `play_ytm`, `enqueue_ytm`, `append_ytm_radio`, `remove_ytm_tracks`. Returns `PlayerState` after every call. |
| `collections_api.rs` | Playlists, favorites, smart playlists (live preview), cover palettes. Every write is a locked read-modify-write of `native-collections.json`. |
| `backup_api.rs` | Backup ZIP export/import (merge / replace, incl. listening history), single-playlist ZIP, M3U/M3U8. |
| `listens_api.rs` | Recap summaries per period, history import (Spotify, Apple Music, Last.fm, ListenBrainz, YouTube Music), JSONL/CSV export, clear, recap due/seen. |
| `lyrics_api.rs` | Lyrics: online cache → sidecar `.lrc` → embedded tag; `parse_lyrics_text`, `cached_lyrics`. |
| `ytm_api.rs` | YouTube Music: response parsers (feed, search, collection, artist, next/radio, library, lyrics), cookie parsing and `SAPISIDHASH`, player-response analysis and stream choice, decipher program building and result validation, music-video lookup. No I/O. |
| `appearance_api.rs`, `artist_api.rs`, `artwork_api.rs` | Material 3 scheme from a cover accent, artist credits and pictures, online cover application, blurred backdrops for Android < 12. |
| `tags_api.rs`, `replay_gain_api.rs` | Tag writing into a temp copy; streaming EBU R128 analysis. |
| `audio_fx.rs`, `dsd_api.rs` | PEQ coefficients/curves/APO text, crossfade gains, ReplayGain factors; DSD → PCM decimator. |
| `playlist_import_api.rs` | Public Spotify / YouTube Music playlist parsing and fuzzy matching. |
| `usb_audio.rs` | `UsbAudioDriver`: device control (EP0, descriptors) and stream control (ring, iso thread). |

Generated bindings (`android/app/src/main/java/uniffi/`) and `jniLibs/` are build outputs and are
not committed. Errors that cross the bridge with a text payload use `#[uniffi(flat_error)]`.

---

## 5. Playback pipeline (`playback/`)

```mermaid
flowchart LR
    UI["UI"] -- PlaybackClient --> MC["MediaController"]
    MC --> SVC["AzuroseMediaService<br/>AzurosePlayer"]
    SVC -- "skip / shuffle / repeat" --> PC["PlaybackCoordinator"]
    PC <--> PE["PlayerEngine<br/>(Rust queue)"]
    PC -- WindowReconciler --> EXO["ExoPlayer [prev, cur, next]<br/>+ spare for crossfade"]
    PC --> HUB["PlaybackHub (StateFlows)"] --> UI
    EXO --> SRC{"DataSource"}
    SRC -- "file / content://" --> LOCAL["Local file"]
    SRC -- "ytm://videoId" --> YDS["YtmDataSource<br/>(1 MiB range chunks)"]
    EXO --> PROC["PEQ · ReplayGain processors"]
    PROC --> AT["AudioTrack"]
    EXO --> USBS["UsbDirectAudioSink<br/>(Direct USB, bit-perfect)"]
```

- **Rust owns the queue.** ExoPlayer holds a three-item window, enough for gapless playback and
  for lockscreen/Bluetooth previous/next. `WindowReconciler` edits it with as few changes as
  possible and never touches the playing item. `mediaId` is the track's `file_path`.
- **Session:** `AzurosePlayer` forwards everything to ExoPlayer except skip, shuffle and repeat,
  which go to the coordinator. The `MediaLibrarySession` serves the notification, lockscreen,
  Bluetooth (AVRCP) and Android Auto. `CoverProvider` exposes `filesDir/covers` read-only.
- **Crossfade:** `CrossfadeFsm` runs two ExoPlayers with equal-power gains (0–12 s). Sequential
  album tracks stay gapless. Streams never crossfade.
- **DSP:** `ParametricEqAudioProcessor` (double-precision biquads matching `azurose-core::peq`) and
  `ReplayGainAudioProcessor` (boosts; attenuation goes through `ExoPlayer.volume`).
- **DSD:** `DsfExtractor` / `DffExtractor` expose `.dsf` / `.dff`. A sink that accepts DSD keeps it
  bit-exact; otherwise `DsdPcmAudioRenderer` decodes with the Rust multi-stage FIR decimator.
- **Route changes:** `AudioRouteWatcher` pauses when a headphone-class output connects or
  disconnects.

### Direct USB (`playback/usb/`, `rust/azurose-usb`)

1. The manifest's `USB_DEVICE_ATTACHED` filter targets `UsbAttachActivity`, so Android can
   remember the USB permission.
2. `UsbDacController` claims the AudioControl/AudioStreaming interfaces and hands the `usbdevfs`
   fd plus raw descriptors to `UsbAudioDriver`.
3. `azurose-usb` switches the DAC clock to the track's exact rate, packs PCM bit-for-bit and
   streams multi-URB isochronous transfers with asynchronous feedback.
4. Volume and ReplayGain go to the DAC's hardware Feature Unit when present, so PCM stays
   bit-perfect; the session switches to `PLAYBACK_TYPE_REMOTE` so the volume keys drive it.
5. Start-of-track protection: warm-up silence, a muted DAC while the rate changes, a 60 s hot
   standby on pause. DSD silence is the `0x69` idle pattern.
6. `UsbKeepAlive` plays an inaudible heartbeat so OEM power managers don't freeze the app.

---

## 6. YouTube Music (`online/ytm/`, `feature/ytm/`, `rust/azurose-core/src/ytm/`)

Optional and off by default (**Settings → YouTube Music**). When it is on, the **YT Music** tab
replaces **Stats** in the bottom bar (Stats moves to a button in the Library header).

```mermaid
flowchart LR
    UI["feature/ytm<br/>YtmViewModel"] --> REPO["YtmRepository"]
    REPO --> IT["InnertubeClient<br/>WEB_REMIX · VISIONOS · ANDROID_MUSIC"]
    REPO --> PARSE["ytm_api parsers (Rust)"]
    EXO["ExoPlayer"] --> YDS["YtmDataSource"] --> RES["YtmStreamResolver"]
    RES --> IT
    RES --> DEC["YtmDecipher<br/>JavaScriptSandbox + yt-dlp ejs solver"]
    RES --> PICK["ytm_analyze_player (Rust)"]
    AUTH["YtmAuthStore<br/>noBackupFilesDir/ytm/account.json"] --> IT
    LOGIN["YtmLoginActivity (WebView)<br/>or YtmSignInSheet / YtmShareImportActivity<br/>(cookies.txt · share · paste)"] --> AUTH
```

- **Browsing.** Home, Explore and Search work without an account; Library (playlists and liked
  songs) needs one. Kotlin makes the request, Rust parses the JSON
  (`azurose-core/src/ytm/parse.rs`, the same functions as the desktop's `innertube.rs`).
- **A stream in the queue** is a core `Track` with `id = file_path = "ytm:<videoId>"`,
  `play_uri = "ytm://<videoId>"` and a `ytm` payload. It lives in memory only: it is not saved in
  the session, gets no play count and never crossfades. Its listens are recorded with the
  `vid` field, like the desktop.
- **Stream resolution** (`YtmStreamResolver`), tried in order:
  1. VISIONOS player, anonymous (plain URLs).
  2. Signed in: WEB_REMIX player with the `signatureTimestamp` from the current `base.js`; the
     signature and `n` parameter are solved by yt-dlp's `ejs` solver inside
     `androidx.javascriptengine` (a sandboxed V8 process), following Kopuz's approach.
     Signed in with **High** quality, WEB_REMIX goes first (it offers the account's best formats).
  3. A 403/410 while reading invalidates the cached URL, resolves again and resumes at the same
     byte only when the re-resolved `itag` and content length still match (failing cleanly otherwise
     rather than mixing containers). Resolved URLs are cached (48 entries) until shortly before they
     expire.
- **Autoplay Radio.** When the playing item is a stream and nothing follows it, the coordinator
  appends the song's radio (`next` with `RDAMVM<videoId>`), as on the desktop.
- **Lyrics** for streams: cached online pick → YouTube Music timed lyrics (Musixmatch, via the
  ANDROID_MUSIC client) → the enabled lyrics providers' best match → YouTube Music plain lyrics.
- **Music video.** Now Playing has a Cover / Video switch for streams. `YtmVideoView` finds the
  official video (`next` counterpart, then a video search), plays it **muted** in its own
  ExoPlayer at up to the chosen height (480/720/1080p), and keeps it in step with the song by
  relative progress (`mapPosition`, the desktop's `map_position`). The song's audio, queue and
  history are unaffected; the video player exists only while the view is shown.
- **Privacy.** Cookies are stored in `noBackupFilesDir/ytm/account.json` (owner-only, written
  atomically), cross the FFI boundary as an opaque `YtmCookiesInfo` object (never a Kotlin
  `data class` `toString()`), are never logged, never put in a backup ZIP and never sent anywhere
  but Google (OkHttp's network interceptor strips `Cookie`, `Authorization`, `X-Goog-AuthUser` and
  `X-Origin` on any cross-host redirect). The in-app sign-in WebView (`YtmLoginActivity`) uses the
  device WebView's Chromium User-Agent with WebView markers stripped, restricts navigation to HTTPS,
  and wipes its cookies and storage as soon as sign-in completes or the screen closes; fallback import
  via `cookies.txt` (file picker or Android share sheet) and pasted `Cookie` header is also
  supported. Signing out deletes the file and clears cached streams.

---

## 7. Library and storage (`data/`, `azurose-core/scanner`)

- **Sources:** MediaStore audio and SAF trees picked with read + write grants. An unreadable tree
  returns `null`, so its tracks are not mistaken for deleted ones.
- **Scan:** discovery → metadata (lofty; DSF/DFF probing) → album grouping → covers (thumb + full,
  full capped at 720 px) → prune of missing tracks under readable roots.
- **Tag editing:** `TagFileWriter` edits a temp copy (`edit_tags_in_file`) and writes it back with
  `SafeRewrite` (original restored on failure); API 30+ asks once per batch.
- **ReplayGain scan:** `ReplayGainScanner` decodes with `MediaCodec` and feeds PCM to the Rust
  R128 analyzer (−18 LUFS); results go into `library.json`.
- **Online lookups** (`online/`): lyrics (LRCLIB, NetEase, KuGou, Lyrics.ovh), album covers
  (iTunes, Deezer, MusicBrainz + Cover Art Archive), artist pictures (NetEase → TheAudioDB →
  fanart.tv → Discogs → Deezer), public Spotify / YouTube Music playlists.
- **Listening history:** a listen is recorded when the play counts (half the track or 4 min); a
  counted, unfinished listen is checkpointed to `listens/pending.json` on every session save.
- **Backup:** ZIP with collections, stats, listening history, settings and playlist covers;
  **merge** or **replace**; entry-count, size and ratio limits; path-traversal names rejected;
  track ids remapped to the local library; device-local settings never overwritten.

---

## 8. Stored data

| Path | Contents |
|---|---|
| `filesDir/library.json` | Tracks and albums (incl. ReplayGain results), camelCase |
| `filesDir/native-collections.json` | Favorites, playlists, smart playlists, camelCase |
| `filesDir/native-settings.json` | Settings, PascalCase; unknown keys round-trip. Android-only keys: `AndroidSafTrees`, `AndroidUseMediaStore`, `AndroidUsbBitPerfect`, `AndroidUsbDsdMode`, `AndroidUsbWarmupMs`, `AndroidUsbKeepAlive`, `AndroidBackupSourceRoots`. Shared with desktop incl. `YtmEnabled`, `YtmQuality`, `YtmAutoplayRadio`, `YtmVideoMaxHeight`. |
| `filesDir/native-stats.json` | Play counts and last plays |
| `filesDir/listens/` | `<year>.jsonl` (same lines as desktop), `pending.json` |
| `filesDir/native-session.json`, `native-queue*.json` | Restored local queue and position (streams are left out) |
| `filesDir/covers/`, `artists/`, `listen_art/`, `lyrics_cache/` | Covers, artist pictures, history art, online lyrics |
| `filesDir/native-error.log` | Unexpected errors |
| `noBackupFilesDir/ytm/account.json` | YouTube Music cookies (never backed up, never exported) |

Writes are crash-safe (atomic rename with a one-generation `.bak`). Android's own cloud backup is
off (`allowBackup="false"`); the backup ZIP is the only export.

---

## 9. Contracts shared with Azurose for Linux

| Contract | Detail |
|---|---|
| `azurose-core/src/ui_scheme.rs` | Identical in both repositories, with the same golden test. Change both together. |
| Backup ZIP | `native-collections.json`, `native-stats.json`, `native-settings.json`, `listens/<year>.jsonl`, playlist covers `covers/native_pl_*` or `covers/c_<24-hex>.*`. Compatible both ways; YouTube Music cookies are in neither app's backup. |
| Listening history | `listens/<year>.jsonl` fields (incl. `vid` for YouTube Music plays) and the importers / recap math. |
| Settings keys | PascalCase; unknown keys preserved; never rename. `Ytm*` keys share names and values with the desktop. |
| Cover cache names | `CoverPaths::hash_name` (UTF-16 code-unit hash). |
| Artist pictures | Same file names, crop and lookup order. |
| Track ids | Local track ids are absolute paths; streams use `ytm:<videoId>` and never enter collections. |
| YouTube Music parsing | `azurose-core/src/ytm/` keeps the desktop's function names and fixtures; see [`Parity.md`](Parity.md). |

---

## 10. Build and release

| Piece | Detail |
|---|---|
| Toolchains | Rust ≥ 1.89 (CI 1.99.1) with `aarch64-linux-android`, `x86_64-linux-android`, `cargo-ndk` 4.1.2; NDK 27.3.13750724; JDK 17; AGP 9.5, Kotlin 2.4, Compose BOM 2026.11, Media3 1.11 |
| SDK levels | `minSdk 28`, `targetSdk 35`, `compileSdk 37.2` |
| ABIs | `arm64-v8a`, `x86_64` |
| Build types | `debug` (`.dev`, "Azurose Dev"), `release` (R8, shrink), `benchmark` (release code, debug key, installs as `.dev`, for measuring) |
| Scripts | `build-rust.sh` (cargo-ndk + bindings), `verify-all.sh` (clippy, tests, lint, unit tests, builds, signing checks), `device-test.sh` (ADB helper), `gen-launcher-icon.py` |
| CI | `android.yml`: clippy, Rust tests, cross-build, debug + split release builds, lint, unit tests. `release.yml`: on `v*` tags, signed split APKs + AAB, checksums, private R8 mapping, GitHub release `Azurose X.Y.Z`. |

**Versioning.** `versionName` comes from the tag. `versionCode` is the release's position among
the `v*` tags in version order (v1.0.0 → 1), so never delete a published tag. Split APKs get
`code × 10 + {universal 0, x86_64 1, arm64-v8a 2}`; the AAB keeps the base code.

**Signing.** `AZUROSE_KEYSTORE_PATH`, `AZUROSE_KEYSTORE_PASSWORD`, `AZUROSE_KEY_ALIAS`,
`AZUROSE_KEY_PASSWORD` (all four, or the build stays unsigned); CI reads the matching
`ANDROID_KEYSTORE_*` secrets.

---

## 11. Invariants

- Never call the engine from composition or the main thread: use `UiEnv.io` or a view model.
- Rust owns the queue; ExoPlayer holds only the `[previous, current, next]` window.
- All collection writes go through the locked read-modify-write helpers in `azurose-ffi`.
- An unreadable MediaStore query or SAF tree is left out of a scan, never treated as deleted.
- Direct USB stays bit-perfect: no PEQ, software ReplayGain or resampling on that path.
- Every write to `listens/` goes through the `ListenHistory` worker.
- YouTube Music items never enter playlists, favorites, play counts or the saved session; cookies
  never leave `noBackupFilesDir` and never appear in logs or exceptions.
- Keep on-disk formats, settings keys and backup entry names compatible with the Linux build.
- Release titles are `Azurose X.Y.Z`.
