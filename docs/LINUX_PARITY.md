# Azurose Android ↔ Azurose Linux: parity audit

Audit date: 2026-12-07. Linux reference: `azurose` (iced, `crates/azurose-*`, up to `de8daec` on
`origin/main`). Android: this repo, 1.1.1 (Compose + Media3 + `rust/azurose-core` via UniFFI).

Android uses **Material 3** exclusively (System / Dark / Light color schemes, HCT tonal palettes
generated dynamically from the playing cover's accent, `OverArtwork` dark media tokens for the
full-screen player, sentence-case labels, Material Symbols Rounded icons, and rounded shapes across
all screens, sheets, and dialogs).

## 1. Done in this pass

| Area | Change |
|---|---|
| Direct USB | Userspace UAC1/UAC2 driver (`rust/azurose-usb`, see §2) replaces the AudioFlinger mixer-attribute path: the DAC is driven directly at the track's native rate and bit depth. |
| Theme tokens | Pure Material 3 token layer in `ui/theme/` (`ThemeTokens`, `Theme`, `ThemeResolver`, `ThemePrefs`, `Type`, `Tokens`, `Motion`) with HCT scheme generation in `rust/azurose-core/src/ui_scheme.rs` and `AppColors`/`AppType`/`AppRadii` across all screens. |
| Motion | `ui/motion/`: `pressable`, `enterOnce` cascade (300 ms cubic-out, 8 dp rise; once per screen), circular `PulseDot`, directional push/pop/tab transitions (`screenTransform`). All gated by `LocalMotionEnabled` (off in Battery Saver or with system animations off). |
| Components | Modular components in `ui/components/` (`Locals`, `Format`, `AppSlider`, `Controls` with `AppButton`/`AppChip`/`PlayPauseButton`/`SectionTitle`/`AppDivider`, `Cover` + `ArtistAvatar`, `ScreenHeader`, `Dialogs`, `TextFields`, `TrackRow`, `MiniBar`, `SeekBar`, `TrackActionSheet`, `OnlinePickers`). |
| Screens | Sentence-case Material 3 headers (`Azurose` on Library, plus `Playlists`, `Search`, `Settings`), rounded album cards and now-playing rows, light/dark-adaptive detail heroes tinted from the opened cover, clean Material 3 settings/EQ panels, and Material 3 navigation bar with active indicator pill. |
| Stage 4B (Linux `de8daec`) | Multi-artist credits split per artist and linked in the album hero; generic artist placeholder (never album art); custom artist pictures with reset and a refresh action; persisted lyrics-provider toggles; Settings / Playlists reorganization with backup moved to Playlists; inline playlist rename; filled hearts on albums, playlists and the mini bar; public Spotify / YouTube Music playlist import. |
| Rust core | `backup`, `scanner`, `playback`, `covers` split into module directories like Linux `de8daec` (public paths unchanged). |
| Naming | All internal identifiers unified on `azurose` (`dev.okarin.azurose`, `azurose-*` crates, `AZUROSE_KEYSTORE_*`); see §3. |
| Dev loop | Debug builds use `applicationIdSuffix ".dev"` (`dev.okarin.azurose.dev`) so they install beside a release build; `scripts/device-test.sh` follows. |

## 2. Linux features ported & remaining backlog

Completed in the latest pass:
1. **Userspace Direct USB DAC driver (`rust/azurose-usb`) + Hardware ReplayGain:** UAC1/UAC2
   isochronous `usbdevfs` driver bypassing AudioFlinger completely on API 28+, preserving exact
   sample rate & bit depth, with physical volume buttons via `MediaSession` `PLAYBACK_TYPE_REMOTE`
   and bit-perfect ReplayGain applied through the DAC's hardware Feature Unit (`effective_db =
   user_db + replay_gain_db`).
2. **Online lyrics lookup (`storage/OnlineLyricsLookup.kt`, `ui/player/LyricsPanel.kt`):**
   Multi-provider lookup (LRCLIB, NetEase, KuGou, Lyrics.ovh), interactive Lyric Picker with
   persistent local cache, and batch missing-lyrics fetch in Settings.
3. **Online artwork lookup (`storage/OnlineArtworkLookup.kt`, `ui/components/OnlinePickers.kt`):**
   Multi-provider lookup (iTunes incl. JP store for CJK, Deezer, MusicBrainz / Cover Art Archive),
   Cover Picker in Tag Editor and Album Detail, and batch missing-covers fetch in Settings.
4. **In-process EBU R128 ReplayGain scanner (`rust/azurose-core/src/r128.rs`,
   `storage/ReplayGainScanner.kt`):** Decodes local & SAF tracks via `MediaExtractor`+`MediaCodec`
   into pure-Rust ITU-R BS.1770-4 loudness analysis (`-18.0 LUFS` target), saving per-track and
   pooled album gain/peak directly into `library.json`.
5. **Material 3 theme (`rust/azurose-core/src/ui_scheme.rs`, `ui/theme/`):** Color scheme
   setting (`System` / `Dark` / `Light`), HCT Tonal Spot scheme generation from the playing cover's
   accent, animated 400 ms cross-fade, `OverArtwork` dark media tokens for the full-screen player,
   sentence-case UI copy, Material Symbols Rounded icons, and rounded shapes across all screens,
   sheets, and dialogs.
6. **Multi-source artist pictures (`rust/azurose-core/src/artist_images.rs`,
   `storage/ArtistPictureLookup.kt`, `storage/ArtistPictureManager.kt`):**
   5-service lookup chain (**NetEase → TheAudioDB → fanart.tv → Discogs → Deezer**) with per-service
   rate limits, MusicBrainz ID resolution, key validation, optional compile-time `AZUROSE_FANART_KEY`
   in CI releases, Settings → Artist pictures toggles and debounced key inputs (re-querying misses when
   sources widen), 2 background workers with visible/opened artist priority, 3-error backoff, 30-day
   `misses.json` cache, and face-biased square ≤600 px JPEG crop — shown in the Artists list, artist
   search results, and artist detail hero. Custom user pictures (`c_<hash>.jpg`) are never overwritten
   by auto-fetch, can be reset from the artist page, and Refresh artist pictures re-runs the chain
   for every known artist. A portrait-less artist draws the generic person glyph on `AppColors.Card`
   instead of falling back to an album cover.
7. **EQ restructure & lyrics marker (`ui/AudioPanel.kt`, `ui/PeqPanel.kt`, `ui/player/VolumeEqSheet.kt`,
   `ui/screens/SettingsScreen.kt`, `ui/player/LyricsPanel.kt`):** Player sound sheet shows volume,
   quick PEQ controls (profile/flat chips + live response curve preview), ReplayGain, crossfade, and Direct
   USB status; full Parametric EQ editor (Peaking/Shelf/Pass filters, auto-preamp, user profiles,
   AutoEQ / Equalizer APO import & export) lives in Settings → Equalizer. Synced lyrics now draw
   a single gliding highlight pill + note mark that fades out over instrumental gaps. PEQ band sliders
   and curve previews keep local drag state isolated with throttled live updates so dragging stays smooth,
   and volume writes are throttled to one per 60 ms with a commit on release.
8. **Multi-artist UI & detail-tinted heroes:** `AlbumDetail.artistLinks` (split in Rust) renders as
   wrapped per-artist links with a `+N` overflow in `DetailHero`; `resolveArtistForTrack` resolves
   the artist page from the album credit first, then the track credit. The hero backdrop uses the
   opened album / artist / playlist cover palette instead of the playing track's glow.
9. **Settings / Playlists parity (`9397769`, `a336161`, `de8daec`):** Artist-picture chain order
   NetEase → TheAudioDB → fanart.tv → Discogs → Deezer plus refresh; persisted Online lyrics provider
   toggles (LRCLIB, NetEase, KuGou, Lyrics.ovh) with Fetch lyrics beside them; Resync covers grouped
   under Online artwork; auto-scan ReplayGain grouped with its scan buttons; Backup ZIP actions moved
   from Settings to a sheet launched by the Playlists tab; inline playlist rename (blank names are
   ignored); filled-heart toggles for albums, custom playlists and the mini bar; and public Spotify /
   YouTube Music playlist import with match preview and unmatched list.
10. **Library sorts:** the two Linux additions `played_asc` (least recently played) and `plays_asc`
    (least played) are exposed by `librarySorts()` and shown in the Library sort menu.

Remaining backlog:
1. **Folder watcher** (`core/watcher.rs`). Android relies on MediaStore / manual rescans; a
   `ContentObserver` on MediaStore would be the native equivalent.
2. **Keyboard shortcuts / mini player / tray / MPRIS / Discord RPC** — desktop-only by nature;
   Android covers the same ground with MediaSession, the notification and Android Auto.

Android-only (keep): Android Auto / `MediaLibraryService`, SAF writable folders, the
`ParametricEqAudioProcessor` parametric EQ, battery-aware animation gating, play-stats UI.
The `PRIVATE_MEMORY_BANK` Easter egg (and its visualizer strip under the full-screen player and in
Settings → About) was removed, matching the Linux build where `egg.rs` is gone.

Checked and **not** gaps (an automated first pass claimed otherwise):
- Atomic JSON writes: `azurose-core/src/fsutil.rs` (`write_atomic` + one-generation `.bak`).
- ZIP import safety: `storage/BackupArchive.kt` enforces entry-count, per-file, total and
  decompression-ratio limits; `backup` rejects path-traversal cover names (tested).

## 3. Naming

Both ports are now called **Azurose** (app label, About line, release titles
`Azurose X.Y.Z`, APK names), and internal identifiers match: `applicationId`
`dev.okarin.azurose` (debug `dev.okarin.azurose.dev`), Kotlin package `dev.okarin.azurose`,
crates `azurose-*`, UniFFI namespace `azurose_ffi`, `AZUROSE_KEYSTORE_*` signing variables. The
launcher icon is the Azurose glyph: vector layers generated by `scripts/gen-launcher-icon.py`
(background `#EAF1FF`, monochrome layer for themed icons, white notification icon `ic_notification`).

Migration: older builds shipped as `dev.okarin.rustygrade` and, before that, `dev.okarin.retrograde`.
Android treats the new `applicationId`
as a separate app, so it cannot upgrade those installs in place. Users export a Backup ZIP from the
old install and import it into the new one (playlists, favorites, smart playlists, custom covers,
play stats, settings).
