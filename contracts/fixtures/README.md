# Contract Fixtures (WP2.1)

Real on-disk data written by the two frozen 1.x apps, used by
`crates/azurose-core/tests/contracts/` (`main.rs`, `android.rs`) to prove that the unified core reads every store,
writes it back without losing data, and cross-imports backups between platforms.

Everything here is **synthetic**: generated tones, made-up tags and generated covers. No real
library, device or account data is included. Machine paths are rewritten to neutral roots (see
[Scrubbing](#scrubbing)).

| Folder | App | Built from | Platform |
|---|---|---|---|
| `desktop-1.0.0/` | Azurose 1.0.0 (iced desktop) | tag `legacy-desktop-1.0.0` | Linux x86_64, Xvfb session |
| `android-1.0.1/` | Azurose 1.0.1 (Compose Android, versionCode 2) | tag `legacy-android-1.0.1` | Android emulator, API 35, x86_64 |
| `session-v2/` | Session format 2.0 (engine) | hand-written synthetic set | — |
| `tools/` | Generators and the scrubber used to make the sets | — | — |

## Layout

```
<set>/app/        the app's data folder (desktop AZUROSE_APPDIR, Android /data/data/dev.okarin.azurose/files)
  native-settings.json  native-collections.json  native-stats.json  native-session.json
  native-queue.json  native-queue-original.json  library.json
  listens/<year>.jsonl  covers/c_<hex>.{jpg,png}  artists/misses.json
<set>/exports/    files exported through the app's own UI
  backup.zip                    full collections backup ("Export collections" / "Backup")
  playlist-fixture-mix.zip      single-playlist ZIP export of "Fixture Mix"
  playlist-fixture-mix.m3u8     M3U8 export of "Fixture Mix"
desktop-1.0.0/audio/  one FLAC, one MP3 and one Opus file after the desktop ReplayGain scan
```

`session-v2/` is a hand-written 2.0 session, not an app capture: a shuffled *Square Roots* album
with two "Play next" tracks, the second one current (`CurrentSection: "user"`), repeat-one, plus
`native-queue-user.json`. `crates/azurose-engine/src/queue/tests/session_v2.rs` restores it and asserts
it re-saves byte-identically. The 1.0 file names are unchanged and the new keys are optional, so a
1.0 session still round-trips without gaining a key.

Left out on purpose: `*.bak` files, `.instance.lock`, `native-error.log` (only start-up GPU errors
from the virtual display), `covers/tmp`, and Android `profileinstaller` files.

Exports were renamed from the app's default names: desktop `azurose-collections.zip` and Android
`azurose-backup-20261212.zip` → `backup.zip`; `Fixture Mix.{zip,m3u8}` → `playlist-fixture-mix.*`.

## Music Set

`tools/make_music.py <out-dir>` (needs ffmpeg with libmp3lame and libopus) writes 11 tracks of
3-second tones in 4 albums, each with an embedded generated cover and a different level:

- `Synthetic Ensemble/Test Tones Vol. 1`: 4 FLAC (44.1 kHz / 16-bit)
- `Sine Wave Collective/Square Roots`: 3 MP3 (48 kHz, 160 kbit/s)
- `Noise Lab/Opus Sampler`: 2 Opus
- `Various/Mixed Signals`: 2 FLAC, compilation with two artists

plus `_covers/playlist-cover-{a,b}.png` for custom playlist covers.

`tools/make_listens.py <out.jsonl>` writes 47 ListenBrainz listens (two per month, 2025-01 to
2026-12-10) of those tracks. Both apps imported it through **Stats → Import history**, so the
`listens/*.jsonl` files are written by the apps themselves.

Android also has a SAF-only album (`/sdcard/SafMusic`, with `.nomedia` so MediaStore skips it), made
by copying two tracks with new tags:

```sh
mkdir -p "SafMusic/SAF Corner"
ffmpeg -i "Music/Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac" -map 0 -c copy \
  -metadata album="SAF Corner" -metadata album_artist="Noise Lab" -metadata artist="Noise Lab" \
  -metadata title="Tree Tone" -metadata track=1/2 "SafMusic/SAF Corner/01 - Tree Tone.flac"
ffmpeg -i "Music/Noise Lab/Opus Sampler/01 - Quiet Carrier.opus" -map 0:a -c copy -map_metadata 0:s:0 \
  -metadata album="SAF Corner" -metadata title="Tree Opus" -metadata track=2/2 "SafMusic/SAF Corner/02 - Tree Opus.opus"
touch SafMusic/.nomedia
```

## What Each Set Contains

Both sets were driven through the real UI with the same intent:

- **Likes**: the album *Square Roots* ("Like all tracks"), *A440 Sine*, *Quiet Carrier*.
- **Playlists** with custom covers (same PNG bytes on both sets):
  - *Fixture Mix*: Root Note, A440 Sine, Low Hum, plus Guest Tone (desktop) or Tree Tone from SAF
    (Android); cover `c_bfb699419e76ebbb2dd40cc4.png`.
  - *Opus Only*: the two Opus tracks; cover `c_eb340eedebbf3a788dea9350.png`.
- **Smart playlist** *Fixture Smart*: match any of codec is FLAC, plays ≥ 1, liked; sort by plays
  (descending); limit 25. The built-in default smart playlists are kept as well.
- **Settings** changed from defaults:
  - desktop: Dark scheme, accent from cover off, animations off, GPU dGPU, display backend X11,
    direct volume bridge `hardware-only`, folder watching off, scan on startup on, ReplayGain
    album, crossfade 4 s, volume ≈ 0.74.
  - Android: Dark scheme, accent from cover off, scan on startup on, ReplayGain album, crossfade
    4 s, Deezer artwork off, a SAF tree, USB bit-perfect on, DSD mode DoP, USB warm-up 500 ms, USB
    keep-alive off. The emulator has no USB DAC; the USB keys were set through the settings toggles.
- **PEQ**:
  - desktop: profiles *Fixture B* (2 peaking bands, preamp 0) and *Fixture A* (peaking, low shelf,
    high shelf, low-pass, high-pass; manual preamp −4 dB), imported from APO text files through
    **Equalizer → Import**; *Fixture A* is active, EQ on.
  - Android: the same *Fixture A* (pasted as APO text) is active with PEQ on and preamp −4 dB;
    *Fixture B* (2 bands) is saved as a second profile.
- **Playback**: a few tracks played to the end (stats + local listens), then paused mid-track with
  shuffle on and repeat-all, so the session and both queue files are non-trivial.
- **ReplayGain**:
  - desktop: **Settings → General → Scan now** runs rsgain, which writes `REPLAYGAIN_*` tags into
    the files (also into the Opus files; no `R128_*` tags). `library.json` holds no gain values.
    `desktop-1.0.0/audio/` keeps three tagged files.
  - Android: the scan does **not** write tags to files; values are stored only in `library.json`
    (`replayGain { albumGain, albumPeak, trackGain, trackPeak }`). One quiet Opus track has
    `trackGain` clamped to 24.0.

Known format differences the tests rely on:

- The desktop backup ZIP holds only `native-collections.json` and `covers/native_pl_*`. The
  Android backup ZIP also holds stats, settings, `listens/<year>.jsonl` and covers named
  `covers/c_<hex>.*`.
- Android track IDs are MediaStore paths under `/storage/emulated/0/Music/…`, or
  `/saf/primary:SafMusic/…` for SAF tracks.

## How the Sets Were Made

**Desktop 1.0.0**

1. `git worktree add <dir> legacy-desktop-1.0.0`, then `cargo build --release`.
2. Ran `target/release/azurose` with `AZUROSE_APPDIR=<scratch>/appdir` (never `~/.azurose`) inside
   `Xvfb :77 -screen 0 1600x1000x24`, a private D-Bus session and `xdg-desktop-portal-gtk` for file
   dialogs. Rendering used lavapipe: `WGPU_BACKEND=vulkan`,
   `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`, `GDK_BACKEND=x11`.
3. Added the music folder, then did the steps above with `xdotool`, exported through the
   Playlists page, and quit with Ctrl+Q so the session was flushed.

**Android 1.0.1**

1. `git worktree add <dir> legacy-android-1.0.1`; in it
   `ABIS=x86_64 PROFILE=release ./scripts/build-rust.sh`, then
   `./gradlew assembleRelease -PversionName=1.0.1 -PversionCode=2`. The unsigned APK was
   zip-aligned and signed with the local Android **debug** key (not the release key).
2. AVD `system-images;android-35;google_apis;x86_64`, music pushed to `/sdcard/Music` and
   `/sdcard/SafMusic`, listens file to `/sdcard/Download`.
3. Drove the UI with `adb shell uiautomator dump` + `input tap`, granted the SAF tree through the
   system picker, exported to `/sdcard/Download`, then pulled `files/` with `adb root`.

## Scrubbing

`tools/scrub.py <src> <dst> <old>=<new> ...` copies a capture and replaces each old path prefix
(longest first) in text files and in text entries inside ZIPs. ZIPs are rebuilt entry by entry with
the same order, names, timestamps, compression and attributes; binary entries and every other file
keep their exact bytes. It fails if an old prefix is still present anywhere.

- desktop: `<scratch>/Music=/home/user/Music`, `<scratch>/appdir=/home/user/.azurose`
- Android: nothing to rewrite. Its paths are already device-neutral
  (`/storage/emulated/0/Music`, `/data/user/0/dev.okarin.azurose/files`); the package name is the
  public application ID.

After scrubbing, every file and ZIP entry was searched for the user name, host name and scratch
paths; nothing was found.

## Regenerating

Use the same app versions, run the steps above, scrub with `tools/scrub.py`, and keep the file
names. The tests in `contracts/` compare structure and values, not bytes, so timestamps and
cover hashes may change as long as the content above is reproduced.
