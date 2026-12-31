# azurose_platform

The Azurose mobile platform plugin: everything Android- and iOS-specific that is **not** Dart.
Both native sides talk to the shared Rust engine directly over uniffi (never through Dart);
the Dart surface in `lib/azurose_platform.dart` is only the small method channel for engine
bootstrap, Android permissions/feed refreshes and iOS library roots.

## Android (`android/`)

The Kotlin library (namespace `dev.okarin.azurose.platform`):

- `dev.okarin.azurose.playback` — the ported "Keep" playback files from the frozen
  Compose app (`AzuroseMediaService`, `AzurosePlayer`, `PlayerFactory`, `MediaItems`,
  `CoverProvider`, `AudioRouteWatcher`, `PlaybackCommands`, plus `usb/`, `dsd/`,
  `dsp/`), adapted in WP6.2 to drive the Rust engine over uniffi instead of the
  legacy Kotlin coordinator.
- `AzuroseMobileBackend` — the `MobilePlaybackBackend` uniffi foreign trait
  (ExoPlayer/Media3 execution, USB-direct player swaps, position polling, DSP),
  also the session player's hooks and its engine-snapshot sink (deduplicated via
  `SessionStateProjection` so progress-only ticks do not trigger redundant Media3
  session updates). Shared-output players (`PlayerFactory`) use a tuned
  `DefaultLoadControl` (400 ms streaming playback buffer / 1.2 s rebuffer,
  15–50 s steady-state, leaving local-playback defaults untouched; Direct USB
  keeps conservative defaults) and a `MediaCodecVideoRenderer`
  surface-swap workaround for `OMX.qcom.*` decoders so Qualcomm OMX re-inits
  cleanly instead of throwing `IllegalArgumentException` when switching from
  `PlaceholderSurface` to Flutter's `ImageReaderSurfaceProducer`. `GooglevideoDataSource`
  uses Media3 `OkHttpDataSource` backed by a shared HTTP/2 `OkHttpClient` connection
  pool (`followSslRedirects(false)`), and `load()` starts prefilling immediately
  (full-track buffer up to 64 MiB for audio-only streams, or parallel 2 MiB video +
  1 MiB audio head buffers for `StreamWithVideo` MVs) while jumping `applyLoad` ahead
  of queued UI frames (`postAtFrontOfQueue`, `loadSeq`-guarded). `GooglevideoStreamCache`
  retries transient transport/timeout/5xx/429 chunk errors up to twice and never
  re-pumps permanent 4xx errors; once an audio-only stream finishes buffering,
  `GooglevideoPreloadCoordinator` automatically preloads the queued next audio
  stream (`setNext`) in the background (suppressed while an adaptive
  `StreamWithVideo` MV is active so video bandwidth is never contended) and
  promotes it on gapless advance or manual skip so transitions start straight from disk.
- `AzuroseMediaService` — the foreground `MediaLibraryService`: browse tree and
  custom commands call the engine directly via uniffi (never through Dart), and the
  service calls `engine_init` itself when started without the UI.
- `dev.okarin.azurose.platform.AzurosePlatformPlugin` — the Flutter plugin class:
  registers the backend singleton on engine attach (before Dart's first bridge
  `init`, so both faces share the one engine) and serves the `ensureEngine`,
  `engineInstanceId`, `refreshLibraryFeed`, `checkPermissions` and
  `requestPermissions` method-channel calls.
- `uniffi/azurose_bridge/` — **generated** Kotlin bindings (uniffi). Regenerate with
  `tools/android/generate-uniffi-bindings.sh` whenever `crates/azurose-bridge`'s
  uniffi surface changes; never edit by hand.
- Manifest merges the media service, cover provider and USB attach activity into the
  app. The app's `applicationId`, signing and `versionCode` are never touched here.

## iOS (`ios/`, WP9.4–WP9.6)

The Swift library (`ios/Classes/`, podspec `ios/azurose_platform.podspec`, iOS 15+,
Swift 5.9+ source compiled in Swift 5 language mode because Xcode's `SWIFT_VERSION`
accepts `5.0`/`6.0`) implements the same `MobilePlaybackBackend` foreign trait with
`AVAudioEngine` and adds Now Playing + security-scoped library roots:

- `AzuroseIosBackend.swift` (+ `AzuroseIosBackend+{Graph,Load,QueueControl,FadeAndDsp,SessionAndPoll,TrackPayload}.swift`) — the uniffi `MobilePlaybackBackend`:
  - Graph: `primaryPlayer` + `sparePlayer` → `crossfadeMixer` → `AVAudioUnitEQ` (32 bands,
    bypassed when PEQ is off) → `mainMixerNode` → `outputNode`.
  - **Gapless:** `setNext` queues the next track on the active `AVAudioPlayerNode` when both have
    the same sample rate and channel count, for `AVAudioFile` and Rust-decoded (DSD/Ogg) tracks in
    any order; its completion reports `advanced` for the queued item or `ended`. A next track waits
    until an active `IosRustPcmPump` has put its last buffer on the node, and DSD → DSD carries the
    decimation filter over (`IosPcmDecoder.continueFrom`).
  - **Crossfade (`BackendDriven`):** `beginCrossfade` loads the incoming file (either
    `AVAudioFile` or `IosRustPcmPump` for DSD/Ogg) on the spare node and steps the equal-power
    ramp on a 40 ms timer; `commitCrossfade` promotes the spare and emits `crossfade_completed`;
    `cancelCrossfade` stops the spare and restores the outgoing volume. All queue/shuffle/repeat/crossfade
    policy stays in Rust.
  - **PEQ** via `AVAudioUnitEQ` (local files) and `IosStreamPeqTap` (`MTAudioProcessingTap` RBJ
    biquad cascade on YouTube Music streams), **ReplayGain** + app volume folded into the player
    node's clip-safe linear `volume` (`pow(10, dB / 20)`), **position polling** on the engine's
    interval, **configuration-change** graph rebuild (for both `AVAudioFile` and Rust PCM tracks),
    and unsupported-format errors (`wma`/`ape`/`wv`/`mpc` fail cleanly).
  - **Rust PCM decoding (`IosRustPcmPump.swift`):** DSD (`.dsf`/`.dff`), Ogg Vorbis
    (`.ogg`/`.oga`) and Opus (`.opus`) decode through UniFFI `IosPcmDecoder`
    (`azurose-core::dsd_pcm`, `symphonia`, `symphonia-opus`; surround is mixed down to stereo) and stream float32 buffers into `AVAudioPlayerNode`, sharing PEQ, ReplayGain, crossfade and routing.
  - **YouTube Music streaming & video (`IosStreamPlayer.swift`, `IosStreamPeqTap.swift`,
    `IosGooglevideoLoader.swift`, `IosGooglevideoSessionDelegate.swift`,
    `IosStreamRangeCursor.swift`, `IosStreamTempBuffer.swift`, `IosVideoTextureChannel.swift`,
    `IosYtmSignIn.swift`):** Opt-in on iOS (off by default, with a user-responsibility warning
    dialog in Settings → Online). Streams MP4/AAC audio (with live 32-band PEQ via
    `MTAudioProcessingTap`) and optional synchronized H.264 music video over HTTPS (`azurose-gv://`
    resource loader with client-matching headers and 4 MiB chunked Range requests). Bytes reach
    `AVPlayer` while they download, never after a whole chunk, and playback starts on the first
    buffered audio (`playImmediately`). Audio streams
    up to 64 MiB sequentially buffer into a temporary file (`IosStreamTempBuffer`), and once the
    active track finishes buffering, `IosStreamPlayer` preloads the next queued stream (`setNext`)
    in the background for near-instant transitions and skips. Optional video renders via
    `FlutterTexture` + `AVPlayerItemVideoOutput` on `dev.okarin.azurose/video`, automatically
    detaching while backgrounded so audio keeps playing smoothly with the screen locked. In-app
    Google sign-in runs in a non-persistent `WKWebView` modal (`signInYtm`).
  - Supported formats: FLAC, ALAC, AAC/M4A, MP3, WAV, AIFF (`AVAudioFile`), plus DSD
    (`.dsf`/`.dff`), Ogg Vorbis (`.ogg`/`.oga`) and Opus (`.opus`) via `IosPcmDecoder`.
  - Capabilities: `bitPerfect = .unverified`, `gapless = true`,
    `crossfade = .backendDriven`, `peqStage = .backend`, `dsd = .pcmConvert`,
    `hwVolume = false`, `video = true`.
  - **Never bit-perfect:** status reports `"Sample-rate matched"` only when
    `AVAudioSession.sampleRate` equals the file rate, otherwise `"Shared output"`.
- `IosAudioSession.swift` — `AVAudioSession` category `.playback`, activation,
  `setPreferredSampleRate(fileRate)` for USB DACs/external interfaces, interruption
  handling (pause on began; on `.ended` with `.shouldResume` the backend asks the engine to
  resume through `engineSend`), and route-change refresh/pause on `.oldDeviceUnavailable`.
- `IosPeqMapper.swift` — pure mapping of `PeqChainU`/`PeqBandU` (`pk`/`lsq`/`hsq`/`lp`/`hp`)
  onto `AVAudioUnitEQ` filter types, preamp `globalGain`, Nyquist skipping, and the Q → octave
  bandwidth formula `bw = 2 * asinh(1 / (2 * Q)) / ln(2)`.
- `IosNowPlaying.swift` — `MPNowPlayingInfoCenter` (title, artist, album, duration,
  elapsed/rate, artwork decoded off-main from the cover path with YTM cover retry) fed by the
  uniffi `engineEvents` stream + a 1 Hz snapshot refresh, and `MPRemoteCommandCenter`
  (play/pause/toggle/next/previous/changePlaybackPosition/changeRepeatMode/changeShuffleMode)
  sending commands straight to `engineSend`/`engineSeek` on a background queue.
- `IosDocumentPicker.swift` — opens `UIDocumentPickerViewController` and ends every pick exactly
  once: files, cancel, swipe, or an answer iOS never sent (checked once a second against what is
  on screen). Only a picker the user can still see refuses the next one (`picker_busy`).
- `IosLibraryRoots.swift` — the app's Files-visible `Documents/` folder plus folders picked
  with `forOpeningContentTypes: [.folder], asCopy: false`. The library stores them as
  `root:<rootId>` (ADR 0002), never as paths: `rootId` is the folder's name (numbered when two
  share it, `documents` for the app's own folder), security-scoped bookmarks are stored in
  `UserDefaults` (`dev.okarin.azurose.ios.bookmarks`) under it, and `engineOpenLibraryRoot` tells
  core where it is in this run. Access is restored at plugin attach and ends when the user removes
  the folder or on teardown. It also serves the other
  documents (`IosDocumentKind`: covers, playlists and backups, listening history, PEQ profiles) as
  temporary copies, and exports: the user picks a **folder**, because some exports are written
  through a temporary file beside the target; access to it lasts until the next export.
- `IosDiagnostics.swift` — `Documents/azurose-ios-log.txt`, a small log of picks and startup
  problems without any file names. It also keeps the app's folder visible in Files, which hides
  an empty one.
- `AzurosePlatformPlugin.swift` — Flutter plugin (`dev.okarin.azurose/platform` +
  `dev.okarin.azurose/video`): restores roots, configures Now Playing, parks the backend, calls
  uniffi `engineInit` with `Application Support/Azurose` (keeping settings/backups out of
  `Documents/`), serves `ensureEngine`, `engineInstanceId`, `pickIosMusicFolders`,
  `forgetIosMusicFolder`, `pickIosMusicFiles`, `pickIosDocuments`, `pickIosExportFile`,
  `takeIosSharedFiles`, `iosAccessibleRoots`, `iosLostRoots`, `iosDiagnosticsLog`, and
  `signInYtm`, and tears down on detach. `ensureEngine` waits at most 5 s for the saved folders.
- `IosMusicImport.swift` — audio files picked in place (`asCopy: false`) or shared from another app
  are copied into `Documents/` (with a direct security-scoped copy fallback if coordinated read
  fails): the same content is reused, a name clash gets a number, `.aif` becomes `.aiff`, and
  formats the library never scans are left out.
- **Share → Azurose.** The plugin is a Flutter scene delegate: audio files another app opens in
  Azurose are copied into `Documents/` (the original is never moved), then Dart is told with
  `iosSharedFilesImported` and fetches the paths with `takeIosSharedFiles`.
- `Classes/Generated/` — **generated** Swift uniffi bindings (`azurose_bridge.swift`,
  `azurose_bridgeFFI.h`, `module.modulemap`; the header/modulemap are wired via
  `SWIFT_INCLUDE_PATHS` in the podspec, and `s.dependency 'rust_lib_azurose'` links
  against the single `rust_lib_azurose.framework` dynamic framework under `use_frameworks!`).
  Regenerate with `tools/ios/generate-uniffi-bindings.sh`
  (`uniffi-bindgen generate --language swift --library ...`) targeting
  `packages/azurose_platform/ios/Classes/Generated/module.modulemap` whenever the uniffi
  surface in `crates/azurose-bridge` changes; never edit by hand. The generated Swift file
  guards its import with `#if canImport(azurose_bridgeFFI)`.

App-side requirements (Runner `Info.plist`, owned by the iOS app target, not this package):
`UIBackgroundModes` includes `audio`, `UIFileSharingEnabled = true` and
`LSSupportsOpeningDocumentsInPlace = true` so the `Documents/` folder is visible in Files, and
`CFBundleDocumentTypes` with `public.audio` so other apps offer Azurose for audio files.

## Dart (`lib/azurose_platform.dart`)

Android methods are unchanged (`ensureEngine`, `engineInstanceId`, `refreshLibraryFeed`,
`checkPermissions`, `requestPermissions`, `signInYtm`). The iOS helpers share the same
channel: `signInYtm()`, `pickIosMusicFolders()`, `forgetIosMusicFolder()`, `pickIosMusicFiles()`,
`pickIosDocuments()`, `pickIosExportFile()`, `iosAccessibleRoots()`, `iosLostRoots()` and
`iosDiagnosticsLog()`. Shared files are handled by the app's own facade
(`app/lib/core/platform/ios_platform.dart`).

Deliberately not ported (WP6.3, engine-side): `PlaybackCoordinator`, `CrossfadeFsm`,
`WindowReconciler` queue-window logic. YouTube Music is compiled into iOS for sideloaded parity,
remains off by default (`ytm_enabled = false`), and requires user acknowledgement of an iOS
disclaimer dialog before enabling.

## Build & test

```bash
# Regenerate the uniffi Kotlin bindings (needs cargo-ndk + the Android SDK)
./tools/android/generate-uniffi-bindings.sh

# JVM unit tests (standalone; needs FLUTTER_ROOT for the embedding compile classpath)
cd packages/azurose_platform/android
FLUTTER_ROOT="$HOME/develop/flutter" ANDROID_HOME="$HOME/Android/Sdk" ./gradlew testDebugUnitTest
```

The native library (`libazurose_bridge.so`, arm64-v8a + x86_64) is packaged by the app
build (builds are split by ABI, WP6.9); this directory does not bundle a prebuilt `.so`.
On-device behaviour (DAC, DSD, background controls) is verified on the owner's hardware
per WP6.8 — never by pairing test devices from CI or agent sessions. The iOS build runs on
GitHub `macos-latest` (`ios.yml`); there is no local Mac/Xcode in the agent environment.
