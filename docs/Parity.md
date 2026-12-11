# Azurose for Android ↔ Azurose for Linux

Reference points: **Azurose for Android 1.0.0** (this repository) and **Azurose 1.0.0 for Linux**
(`Okarin2507/azurose`). Last reviewed 2026-12-10.

The two apps share one Rust core design, one set of data formats and the same backup ZIP. This
page lists what differs, and maps each shared feature to its code on both sides so a change can be
made in both places. The Android architecture is in [`Architect.md`](Architect.md).

---

## 1. Feature matrix

| Area | Linux | Android | Status |
|---|---|---|---|
| Gapless playback, crossfade 0–12 s | libmpv, spare engine | ExoPlayer window, spare player | ✅ Same |
| Parametric EQ (APO / AutoEQ, presets, profiles) | mpv `af` chain | `ParametricEqAudioProcessor` | ✅ Same math (`azurose-core::peq`) |
| ReplayGain playback | mpv, or DAC hardware in direct mode | processors / `ExoPlayer.volume`, or DAC Feature Unit | ✅ Same |
| ReplayGain analysis | `rsgain`, writes tags | in-process R128, stored in `library.json` | ⚠️ Different storage |
| Bit-perfect output | direct ALSA `hw:` + PipeWire bridge | userspace UAC1/UAC2 driver | ✅ Platform-specific |
| DSD (`.dsf` / `.dff`) | — | native DSD, DoP or PCM | ❌ Linux backlog |
| Library scan, multi-disc, compilations, credits | ✓ | ✓ | ✅ Same core logic |
| Folder watching | `notify`, 4 s debounce | rescan / scan on startup | ❌ Android backlog |
| Favorites, playlists, covers, reorder, smart playlists | ✓ | ✓ | ✅ Same |
| M3U / M3U8, playlist ZIP, backup ZIP | ✓ | ✓ | ✅ Compatible both ways |
| Public Spotify / YouTube Music playlist import | ✓ | ✓ | ✅ Same parser and matcher |
| Tag editor | ✓ | ✓ (SAF write requests) | ✅ Same |
| Synced and online lyrics, batch fetch | ✓ | ✓ | ✅ Same providers |
| Online album covers | iTunes, Deezer, MusicBrainz/CAA, Discogs | iTunes, Deezer, MusicBrainz/CAA | ⚠️ Discogs missing on Android |
| Artist pictures | ✓ | ✓ | ✅ Same order and storage |
| Material 3 theme from the cover | ✓ | ✓ | ✅ Shared `ui_scheme.rs` |
| Listening history, Stats, recaps, history import/export | ✓ | ✓ | ✅ Same `listens/<year>.jsonl` |
| **YouTube Music:** Home, Explore, Search, Library | ✓ | ✓ | ✅ Same parsers |
| **YouTube Music:** streaming, Autoplay Radio | ✓ | ✓ | ✅ Same rules, different resolver (below) |
| **YouTube Music:** timed lyrics | ✓ | ✓ | ✅ Same order and labels |
| **YouTube Music:** music video | Full Screen, video's own audio | Now Playing, muted video synced to the song | ⚠️ Different playback model |
| **YouTube Music:** sign-in | browser cookie import | in-app Google sign-in + `cookies.txt`, share sheet or pasted header | ✅ Platform-specific |
| Hover tooltips / long-press hints | `ui::m3_tooltip` everywhere | `Hint` / `HintIconButton` on icon buttons | ✅ Same rule |

---

## 2. Code map

Where the same thing lives in each repository. Keep function names aligned when porting; the Android YTM parsers were ported from the desktop and its
tests were copied with them.

| Concern | Linux (`crates/…`) | Android |
|---|---|---|
| Material 3 scheme | `azurose-core/src/ui_scheme.rs` | `rust/azurose-core/src/ui_scheme.rs` (identical) |
| Settings | `azurose-core/src/settings.rs` | `rust/azurose-core/src/settings.rs` |
| Backup ZIP | `azurose-core/src/zip_archive/`, `controller/playlists.rs` | `rust/azurose-core/src/backup/`, `ffi/backup_api.rs`, `data/backup/BackupArchive.kt` |
| Listening history | `azurose-core/src/listens/`, `controller/listens.rs` | `rust/azurose-core/src/listens/`, `ffi/listens_api.rs`, `feature/stats/` |
| Lyrics parsing | `azurose-core/src/lyrics.rs` | `rust/azurose-core/src/lyrics*` (`LyricsLoader`) |
| Online lyrics / artwork / playlists | `azurose-linux/src/{lyrics_lookup,artwork_lookup,playlist_import}` | `online/{lyrics,artwork,playlist}/` (Kotlin) + Rust parsers |
| YTM models (`YtmTrack`, …) | `azurose-core/src/ytm.rs` | `rust/azurose-core/src/ytm/models.rs` |
| YTM response parsers (`parse_search_response`, `parse_collection_detail`, `parse_next_response`, `parse_home_or_explore_feed`, `parse_artist_detail`, `parse_timed_lyrics_response`, …) | `azurose-linux/src/ytm/innertube.rs` | `rust/azurose-core/src/ytm/parse.rs` |
| YTM HTTP client | `azurose-linux/src/ytm/innertube.rs` (ureq) | `online/ytm/InnertubeClient.kt` (OkHttp) |
| YTM cookies, `SAPISIDHASH` | `azurose-linux/src/ytm/{auth,browser}.rs` | `rust/azurose-core/src/ytm/auth.rs`, `online/ytm/{YtmAuthStore,YtmLoginActivity,YtmCookieImport,YtmShareImportActivity}.kt`, `feature/ytm/YtmSignIn.kt` |
| Material Symbols icons | `azurose-app/src/ui/icon_paths.rs` | `ui/icons/AppIcons.kt` (shared paths 1:1) |
| YTM stream choice | `azurose-linux/src/ytm/stream.rs` | `rust/azurose-core/src/ytm/player.rs`, `online/ytm/YtmStreamResolver.kt` |
| YTM signature / `n` | `yt-dlp` (external) | `rust/azurose-core/src/ytm/decipher.rs` + `online/ytm/YtmDecipher.kt` |
| Music video lookup (`find_counterpart_in_next`, `pick_omv_from_search`) | `azurose-linux/src/ytm/music_video.rs` | `rust/azurose-core/src/ytm/music_video.rs` |
| Music video stream | `azurose-linux/src/ytm/video_stream.rs` | `player.rs::pick_video_stream`, `YtmStreamResolver.resolveVideo` |
| Music video position (`map_position`) | `controller/ytm_video.rs` | `feature/nowplaying/YtmVideoView.kt::mapPosition` |
| Autoplay Radio | `controller/ytm.rs` | `playback/PlaybackCoordinator.kt` (`maybeExtendRadio`) |
| YTM screens | `features/ytm/` | `feature/ytm/` |
| YTM tests | inline JSON in `azurose-linux/src/ytm/*.rs` | the ported inline tests plus captured responses in `rust/azurose-core/src/ytm/testdata/` |

---

## 3. Deliberate differences

- **Where YouTube Music parsing lives.** Linux keeps the parsers in `azurose-linux` next to the
  HTTP client. Android has no Rust HTTP, so the parsers sit in `azurose-core` and Kotlin feeds
  them the response text. The functions and their names are the same.
- **Deciphering.** Linux calls `yt-dlp`. Android cannot run it, so it ships yt-dlp's `ejs`
  solver scripts and runs them in `androidx.javascriptengine`, following Kopuz
  (`decipher.rs`). Anonymous playback uses the VISIONOS client, which needs no deciphering.
- **Music video.** Linux swaps playback to the video's own audio track. Android keeps playing the
  song and shows the video muted, synced by relative progress, so play counts, history and the
  queue never see the video, and turning the video on or off never interrupts the music.
- **Remote artwork accent.** Android does not compute a theme accent from YouTube Music
  thumbnails; the theme keeps the previous accent.
- **Plain-lyrics fallback.** Android also shows YouTube Music's unsynced lyrics when nothing else
  is found (label "YouTube Music").
- **Navigation.** With YouTube Music on, its tab replaces Stats in the bottom bar and Stats moves
  to the Library header; the desktop has room for both.

---

## 4. Backlog

1. **Folder watching** on Android (`ContentObserver` on MediaStore, rescan of changed SAF trees).
2. **Discogs album covers** on Android (`OnlineArtworkLookup`; the token setting already exists).
3. **DSD on Linux** (scanner extensions, probing, DoP / native DSD for direct ALSA).
4. **ReplayGain storage:** decide whether Android also writes tags so results survive a rescan.
5. **Theme accent from YouTube Music artwork** on Android.

---

## 5. Platform-specific by design

- **Linux only:** keyboard shortcuts, mini player, system tray, MPRIS, Discord Rich Presence, GPU
  policy, PipeWire bridge, drag-and-drop.
- **Android only:** `MediaLibraryService` (notification, lockscreen, Bluetooth, Android Auto),
  Storage Access Framework, the userspace USB DAC driver and keep-alive, DSD playback,
  battery-aware animation gating, in-app Google sign-in + share-sheet cookie import.
