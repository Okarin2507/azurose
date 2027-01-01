# Windows Manual Test Checklist (Phase 8 — WinBoat & USB DAC)

Run this checklist on a Windows 10/11 environment (WinBoat container or native Windows x64 machine) using the `azurose-windows-x64-dist` artifact from `.github/workflows/windows.yml`.

> **Safety:** Always verify against a test library or scratch `AZUROSE_APPDIR` first. Never point `tools/perf/windows-measure.ps1` at `%APPDATA%\Azurose`.

---

## 1. Packaging, Installation & SmartScreen (WP8.5)

- [ ] **Checksum verification:** Download `azurose-<version>-windows-x64-setup.exe`, `azurose-<version>-windows-x64.zip`, and `SHA256SUMS.txt`; confirm `Get-FileHash -Algorithm SHA256` matches both entries.
- [ ] **SmartScreen flow (unsigned release):** Launch `azurose-<version>-windows-x64-setup.exe`; confirm SmartScreen → **More info** → **Run anyway** succeeds.
- [ ] **Per-user install:** Complete Inno Setup wizard without UAC elevation (default `PrivilegesRequired=lowest`); confirm Start Menu shortcut and `azurose.exe` launch cleanly with no missing VC++ Runtime DLL errors on a clean Windows install.
- [ ] **Portable ZIP:** Extract `azurose-<version>-windows-x64.zip` into a fresh folder and run `azurose.exe` with `$env:AZUROSE_APPDIR = "$env:TEMP\azurose-portable-test"`; confirm `libmpv-2.dll`, `WebView2Loader.dll`, VC++ DLLs, `LICENSES.txt`, `LICENSE-GPL-3.0.txt`, and `LICENSE-EUPL-1.2.txt` are present.
- [ ] **Upgrade & Uninstall preservation:** Re-run the installer over an existing install (confirm in-place upgrade without duplicate Apps & Features entries), then uninstall and confirm `%APPDATA%\Azurose` is preserved untouched.

---

## 2. Audio Engine & WASAPI Shared / Exclusive (WP8.2, V-06)

- [ ] **WASAPI Shared playback:** Play 44.1 kHz / 16-bit FLAC, 96 kHz / 24-bit FLAC, MP3, and Opus files gaplessly; verify software volume slider, mute, 32-band Parametric EQ, ReplayGain (Track/Album), and crossfade all work audibly without pops or drift.
- [ ] **Device enumeration & hot-plug:** Open Sound / Output menu; verify Windows speakers, headphones, and USB DAC appear cleanly, and unplugging the active DAC surfaces `OutputDeviceLost` without crashing.
- [ ] **WASAPI Exclusive bit-perfect (USB DAC — V-06):**
  - Switch output to `wasapi-exclusive/<DAC>` on a USB DAC with a hardware sample-rate LED/display.
  - Play 44.1 kHz / 16-bit FLAC → confirm DAC locks to **44.1 kHz** and Azurose reports bit-perfect status (PEQ & crossfade bypassed, mpv software volume locked at 100%).
  - Play 96 kHz / 24-bit FLAC → confirm DAC switches cleanly to **96 kHz** with no Windows mixer resampling.
  - Verify volume slider controls `IAudioEndpointVolume` hardware volume/mute if the DAC exposes an endpoint volume control, or cleanly downgrades to fixed 100% if unsupported.
  - Document any V-06 driver/DAC quirks observed in `docs/FLUTTER_MIGRATION_PLAN.md` (D-34).

---

## 3. Windows Platform Integration & Window Chrome (WP8.3)

- [ ] **Borderless Win32/DWM chrome:** Drag title bar to move, double-click to maximize/restore, drag all 4 edges & corners to resize, test Windows Aero Snap (`Win+Left`/`Right`/`Up`), minimize, and crisp rendering across 100% / 125% / 150% DPI scaling.
- [ ] **Mini-player (`Ctrl+M`):** Toggle mini-player via shortcut, player bar button, and tray menu; confirm always-on-top sizing, drag move, exit (`Esc` / Open Azurose), and restored normal window geometry.
- [ ] **SMTC & hardware media keys:** Confirm Windows media overlay shows track title, artist, album, and cover art; verify Play/Pause, Next, Previous, and Seek from media keys / Lock Screen / Windows volume flyout.
- [ ] **System tray & close-to-tray:** Click window close button → confirm first-close "Background play" dialog appears; choose Minimize to tray → window hides while audio continues; double-click tray icon to restore; test tray context menu (Play/Pause, Next, Previous, Mini-player, Quit).
- [ ] **Single instance:** While Azurose is running, double-click or launch `azurose.exe C:\path\to\song.flac`; confirm no second window spawns, existing window raises, and the file opens/plays.
- [ ] **Theme & Wallpaper Accent:** Toggle Windows Dark/Light mode in Windows Settings → confirm Azurose updates live when Theme = System; switch Accent source to **Wallpaper** → confirm palette derives from desktop wallpaper (`SPI_GETDESKWALLPAPER`) or falls back to DWM AccentColor on solid-color desktops.
- [ ] **COM file pickers:** Add library folder, pick custom album/artist cover, import/export M3U8 and backup ZIP using native Windows `IFileOpenDialog` / `IFileSaveDialog` without freezing the UI.
- [ ] **Discord Rich Presence (optional):** Enable Discord RPC in Settings while Discord desktop is open; verify presence connects over `\\.\pipe\discord-ipc-0`.

---

## 4. Paths, Watcher & Backup Portability (WP8.4)

- [ ] **Long paths (>260 chars):** Scan a nested NTFS folder whose audio file path exceeds 265 characters; verify track metadata, folder cover art, sidecar `.lrc` lyrics, tag edits (including embedded cover), and M3U8 export/import all succeed without `\\?\` leaking into `library.json` or UI.
- [ ] **Folder watcher (`ReadDirectoryChangesW`):** While Azurose is running, copy a new FLAC into a watched library folder and later delete it; verify the library updates automatically after debounce.
- [ ] **Cross-platform backup restore:** Import a Linux or Android `backup.zip` into Windows Azurose (both before and after scanning the Windows library); verify playlists, Liked Songs, play stats, listening history, and covers remap cleanly onto `C:\...` track IDs while keeping Windows `LibraryFolders` intact.

---

## 5. YouTube Music & Music Video (WP8.7)

- [ ] **Embedded WebView2 sign-in:** Enable YouTube Music in Settings → Online sources, click **Sign in** → confirm WebView2 window opens, completes Google/YTM login, closes automatically, and displays the signed-in account name. Verify no `azurose-ytm-signin-*` directories remain in `%TEMP%` after closing.
- [ ] **Cookie fallbacks:** Confirm `cookies.txt` and Cookie Header import still work cleanly alongside (or without) WebView2.
- [ ] **Streaming & Music Video:** Play a YTM song with an official music video; open Full Player, toggle **Cover | Video**, verify smooth rendering via `FlutterDesktopPixelBufferTexture`, test Cinema mode (`T` / double-click), and verify closing Full Player / switching back to Cover drops video memory cleanly.

---

## 6. Performance Baseline Measurement (WP8.6)

Run `tools/perf/windows-measure.ps1` against a scratch `AZUROSE_APPDIR` (never `%APPDATA%\Azurose`) seeded with `tools/perf/gen_library.py` or a scratch copy of the owner's library:

```powershell
# 1. Seed a scratch app dir (or copy your library into a temp dir)
$scratch = "$env:TEMP\azurose-perf-win"
python tools\perf\gen_library.py --out $scratch --albums 200 --tracks 3

# 2. Idle + Cold start (60 s)
$env:AZUROSE_APPDIR = $scratch
pwsh -File tools\perf\windows-measure.ps1 `
  -Command .\app\build\windows\x64\runner\Release\azurose.exe `
  -Label win-idle -Duration 60 `
  -Out "$scratch\win-idle.csv" -Summary "$scratch\win-idle.summary" -KeepRunning

# 3. Check against §7.2 Windows budgets
python tools\perf\check_budgets.py --platform windows --summary "$scratch\win-idle.summary"

# 4. Playing FLAC (start a 16/44.1 FLAC manually in the running app, pass its PID)
pwsh -File tools\perf\windows-measure.ps1 `
  -ProcessId <pid> -Label win-playing -Duration 60 -Out "$scratch\win-playing.csv"

# 5. Fullscreen player (open Full Player in the running app)
pwsh -File tools\perf\windows-measure.ps1 `
  -ProcessId <pid> -Label win-fullscreen -Duration 60 -Out "$scratch\win-fullscreen.csv"

# 6. Close the running Azurose instance (launched with -KeepRunning), then clean up scratch dir
Stop-Process -Id <pid>
Remove-Item -Recurse -Force $scratch
```

- [ ] Record the measured Private Bytes (idle / playing / fullscreen), Working Set, CPU %, and cold start in `tools/perf/baselines.md` and refine `tools/perf/budgets.json` if needed (plan §7.2).
