# Android USB DAC Hardware Verification Checklist (WP6.8)

Manual verification on a real Android phone + USB DAC. The JVM unit tests cover the pure
routing/policy logic; this checklist covers the hardware clock, exclusive USB claim, DSD
transport and background behaviour that only a real DAC can confirm.

## Prerequisites

- Android 9+ phone (API 28+) with USB host/OTG, UAC1 or UAC2 USB DAC (UAC2 with native DSD
  preferred; add a DoP-capable DAC and a fixed-level DAC without a Feature Unit if available).
- A DAC whose front panel/LED shows the received sample rate and DSD mode is strongly
  recommended.
- Test files (synthetic/anonymised):
  - PCM FLAC: 44.1 kHz/16-bit, 96 kHz/24-bit, 192 kHz/24-bit.
  - DSD64 and DSD128, both `.dsf` and `.dff` (for the PCM-decoder/extractor paths).
  - Three consecutive tracks from one album (gapless) and two tracks from different albums
    (crossfade).
  - Optional: tracks with ReplayGain track tags (one boosted, one attenuated) and a known
    loudness reference.
- Install the build, plug in the DAC, unlock the phone and grant Azurose USB access (tick
  **Always open** if offered). If the permission dialog is denied, unplug/replug or reselect
  the output to prompt again.
- Open a log window in a terminal:
  ```sh
  adb logcat -c
  adb logcat -v time -s AzuroseUsb AzuroseUsbSink AzuroseBackend AzuroseRoute AzuroseKeepAlive AzuroseMediaService
  ```
- Output selection: **Settings → Audio output → USB DAC (direct) · Bit-perfect** (or the
  player's Audio panel → Output device). The engine stores this as `AudioDevice = usb-direct`.
- DSD mode (`auto` / `native` / `dop` / `pcm`), start-up silence and background keep-alive are
  device-local settings (`AndroidUsbDsdMode`, `AndroidUsbWarmupMs`, `AndroidUsbKeepAlive`).
  Use the Settings controls if present; otherwise with the app force-stopped edit
  `files/native-settings.json` via `adb shell run-as dev.okarin.azurose`, then relaunch.

## 1. USB Direct Bit-perfect PCM (44.1 / 96 / 192 kHz)

- [ ] Select **USB DAC (direct) · Bit-perfect**. Expected: USB permission prompt (first
      time), then the output chip shows **Bit-perfect** and logcat prints
      `Opened <DAC> (UAC2/HS): rates=[...] bits=[...] ...` and
      `Configured USB DAC bit-perfect: UAC2 <rate> Hz <bits>-bit (<n>B/slot) <ch>ch ...`.
- [ ] Play the 44.1/16, 96/24 and 192/24 FLACs in turn. For each track:
  - logcat `Configured USB DAC bit-perfect` shows the exact source rate and bit depth
    (`44100 Hz 16-bit`, `96000 Hz 24-bit`, `192000 Hz 24-bit`);
  - the DAC display/LED matches the source rate (no 48 kHz fallback);
  - audio comes only from the DAC, not the phone speaker;
  - the chip stays **Bit-perfect** (a lossy MP3 shows **Direct**, never **Bit-perfect**).
- [ ] Switch between the three rates within one album/queue; confirm each change reconfigures
      the DAC and plays cleanly after the short warm-up.
- [ ] If the DAC exposes a UAC Feature Unit volume control: press the phone volume keys and
      confirm DAC hardware volume changes (`DAC hardware volume: ...` in logcat), with the
      audio path still reporting **Bit-perfect** / "Hardware volume on the DAC".
- [ ] On a fixed-level DAC (no hardware volume): volume keys show the locked-volume hint and
      samples remain unscaled ("Samples stay at 100%").

## 2. PEQ & ReplayGain Bypass in Bit-perfect Mode (D-28)

Use an obviously audible PEQ profile (for example a −12 dB peak at 1 kHz, or a +6 dB preamp)
and ReplayGain mode **track** with tagged +6 dB / −6 dB files.

- [ ] With USB Direct active: open Settings → Equalizer; confirm the editor is disabled with
      the D-28 notice ("Equalizer bypassed by bit-perfect output") and stored profile intact.
- [ ] Play the test tone/track direct. Compare with **System default** output at the same DAC
      hardware volume: Direct output must be unaltered (no EQ boost/cut, no ReplayGain
      attenuation); logcat must not show processor activity.
- [ ] If the DAC has hardware volume: play tagged tracks direct and confirm logcat shows
      `DAC HW ReplayGain: ... dB` (and a hardware-volume change for the tag) while the PCM
      stream stays bit-perfect. On a fixed-level DAC confirm ReplayGain is bypassed (no
      software attenuation, no chip on samples).
- [ ] Switch from USB Direct to **System default** while playing: PEQ and ReplayGain
      immediately re-engage (audible EQ and gain change; EQ editor becomes editable).
- [ ] Switch back to **USB DAC (direct) · Bit-perfect**: EQ/ReplayGain are bypassed again and
      the editor disables again. Repeat the toggle once while playing a track to confirm both
      transitions are clean (no crash, no stuck attenuation, no extra stream).

## 3. DSD64 / DSD128 Routing (Native / DoP / PCM fallback)

Keep the DAC/headphone volume low while testing DoP: a DAC that does not understand DoP can
play it as noise. `auto` deliberately never chooses DoP.

- [ ] Set `AndroidUsbDsdMode = native`, play the DSD64 and DSD128 files.
  - Native-capable DAC: log `Configured USB DAC bit-perfect: ... DSD64 NATIVE, wire ...` (or
    `DSD128 NATIVE, wire ...`), chip **Bit-perfect** (DSD), DAC shows native DSD rate.
  - Native-unsupported DAC: falls back to PCM decode at a DAC-supported rate (log shows a PCM
    configure, not DSD), chip **Direct** (not Bit-perfect), audio still plays.
- [ ] Set `AndroidUsbDsdMode = dop`, play DSD64/128.
  - DoP-capable DAC: log `... DSD64 DOP ...` / `DSD128 DOP`, chip **Bit-perfect** (DSD).
  - DoP-unsupported DAC: PCM fallback at a supported rate, no DoP stream sent.
- [ ] Set `AndroidUsbDsdMode = pcm`: both DSD rates always decode to PCM (no DSD alt-setting
  claim), chip **Direct**.
- [ ] Set `AndroidUsbDsdMode = auto`: Native is used when supported; a DoP-only DAC is NOT
  sent DoP and falls back to PCM; otherwise PCM fallback.
- [ ] Play a mixed PCM → DSD64 → PCM → DSD128 queue: each format transition reconfigures the
  DAC cleanly (no crash/dropout) and the chip changes between **Bit-perfect** and **Direct**.
- [ ] Start a DSD track, then change `AndroidUsbDsdMode` (e.g. `native` → `pcm`): the active
  DSD track re-prepares and switches route without restarting the app.
- [ ] Verify `.dsf` and `.dff` both decode/route correctly (LSB-first DSF bit reversal).

## 4. Gapless & Crossfade

- [ ] With USB Direct active, set Crossfade to 4 s and play the three-track same-album set:
      transitions are gapless with no fade, no silence gap, and the crossfade control is
      disabled in the UI while direct.
- [ ] On USB Direct, advance between different albums with crossfade still set: no fade is
      attempted (log shows no fade errors; the engine falls back to gapless only).
- [ ] Switch to **System default**, play the cross-album tracks with Crossfade 4 s: a smooth
      equal-power overlap occurs; no click or stalled queue at the boundary.
- [ ] During a shared-output fade, press pause / seek / Next: the fade cancels cleanly and
      playback continues/stops as expected with no stuck fade state.
- [ ] Switch back to USB Direct while playing: crossfades are blocked again and gapless
      remains intact. A DSD track never fades (skipped by engine policy + backend guard).

## 5. Disconnect / Replug, Unsupported Rate and Output Switching

- [ ] While playing USB Direct, unplug the DAC:
  - logcat shows `USB DAC detached while direct; falling back to shared output` (and session
    close / kernel hand-back);
  - the app does not crash or hang; the output chip leaves **Bit-perfect** and reports the
    shared/fallback state; playback either pauses or continues through the system output.
- [ ] Replug the DAC (AudioDevice still `usb-direct`):
  - the session reopens (`Opened <DAC> ...`), the USB permission prompt appears only if not
    remembered;
  - press play / resume and confirm USB Direct is active again with the correct rate and
    **Bit-perfect** chip. (A plug-in may pause current playback first; this is intentional.)
- [ ] Repeat unplug while paused, while playing a DSD track, and during a shared-output
      crossfade: no crash, clean recovery on replug.
- [ ] Unsupported-rate fallback: play a 192 kHz/24-bit track on a DAC that only supports
      44.1/48/96 kHz.
  - logcat shows the unsupported-rate fallback and session release;
  - playback continues via system output (chip not Bit-perfect), no crash;
  - moving to the next 96 kHz track automatically restores USB Direct (`Configured ... 96000 Hz`);
  - moving back to the 192 kHz track falls back again.
- [ ] Switch output USB Direct → System default while playing: the DAC is released and the
      kernel driver reattaches; system audio routes through the DAC again, no exclusive-claim
      conflict. Switch back to USB Direct: claim succeeds and bit-perfect resumes.
- [ ] Deny the USB permission once, then reselect USB Direct: the prompt appears again (or
      the permission-required message shows) and granting it recovers USB Direct without an
      app restart.

## 6. Background Playback with Activity Killed

- [ ] Play a USB Direct track, enable `AndroidUsbKeepAlive`, then press Home / lock the screen
      and swipe Azurose out of Recents.
- [ ] Confirm audio keeps playing on the DAC without interruption:
  - notification / lockscreen play-pause and Next/Previous work;
  - physical volume keys change the DAC Feature Unit volume when supported;
  - `adb shell dumpsys activity services dev.okarin.azurose` shows `AzuroseMediaService`
    running; `adb shell dumpsys media_session` shows the active Azurose session;
  - logcat shows `Keep-alive started` while direct plays and no `USB dropout` warnings over
    a 10+ minute screen-off run; leaving Direct shows `Keep-alive stopped`.
- [ ] Reopen the app from Recents: the UI re-attaches to the same engine/player state
      (`engineInit ... reused=true id=...` matches the plugin log id) and playback state /
      position continue.
- [ ] Disable `AndroidUsbKeepAlive` and repeat a short screen-off check to confirm the
      heartbeat stops (`Keep-alive stopped`) and playback still works where the OEM allows it.

## Sign-off

| Area | DAC / Android version | Result (pass/fail) | Notes / logcat excerpt |
|---|---|---|---|
| PCM 44.1 / 96 / 192 kHz direct bit-perfect | | | |
| PEQ + ReplayGain bypass / re-engage | | | |
| DSD64 / DSD128 native / DoP / PCM | | | |
| Gapless / crossfade / direct bypass | | | |
| Unplug / replug / unsupported rate / output switch | | | |
| Background playback, Activity killed | | | |

## Known notes

- Output selection is the engine's **Audio output** device (`AudioDevice = usb-direct`); the
  legacy `AndroidUsbBitPerfect` toggle is not what enables Direct USB on the ported Android
  backend.
- `BitPerfectKind`, the status text and the coded GAP-E8 `BitPerfectReason` list cross the
  uniffi bridge (`OutputStatusU.bit_perfect_reasons`, `StreamInfoU.bit_perfect_reasons`, and
  generated `BitPerfectReasonU`); Android populates the direct-stream reasons (lossy codec,
  bit-depth reduction, DSD-to-PCM) and the shared-path alteration reasons, while the engine
  still adds `SharedOutput` when a saved direct output is inactive.
- Direct USB deliberately bypasses all software DSP/volume; `Direct` (not `Bit-perfect`) for
  DSD→PCM conversion and lossy decoding is expected, not a regression.
