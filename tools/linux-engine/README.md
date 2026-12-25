# Linux High-Refresh-Rate VSync Engine Patch

Stock Flutter Linux (`libflutter_linux_gtk.so`, 3.50.3) renders onto a desynchronized Wayland subsurface (`FlViewRendererSubsurface` with `eglSwapInterval(0)`), so Wayland already presents every frame immediately without touching GTK's Cairo draw loop. However, `fl_engine.cc` does not pass `FlutterProjectArgs.vsync_callback`, causing the engine to fall back to `VsyncWaiterFallback` hardcoded at **60.0 FPS** (`16.67 ms`) even on 144 Hz / 240 Hz / 360 Hz displays (upstream tracking: `flutter/flutter#183703`, `#191245`).

This directory keeps the fix as **one small, removable patch** instead of a custom embedder:

- `engine.env` — exact pinned Flutter SDK & engine revision (`3.50.3` / `95122026668d749d712dbdb069255e7385e5029f`), matching the Dart AOT snapshot hash of stock `flutter build linux --release`.
- `vsync-high-refresh.patch` — wires `FlutterProjectArgs.vsync_callback` in `fl_engine.cc` to a main-thread GLib `GSource`:
  - **Wayland:** attaches a `wl_surface_frame` callback on a private `wl_event_queue` (via `wl_proxy_create_wrapper`) right before `eglSwapBuffers` on the subsurface, dispatching it directly on the GTK main thread right after GDK reads the Wayland socket (zero thread hop, zero `wl_display_read_events` contention) at the compositor's exact hardware refresh rate (144 Hz / 360 Hz / VRR, including across multi-monitor drags), with commit/occlusion watchdogs and zero idle CPU.
  - **X11 / headless fallback:** paces the `GSource` ready time at `gdk_monitor_get_refresh_rate` (`fl_engine_notify_display_update`).
  - **Kill switch:** setting `AZUROSE_DISABLE_HIGH_HZ_VSYNC=1` disables the custom VSync callback and reverts to stock 60 Hz for A/B comparison.
- `install-patched-engine.sh` — drops the CI-built `libflutter_linux_gtk.so` into a release bundle (default `~/.local/opt/azurose-dev`), verifying SHA-256, the Dart snapshot hash, and `libfontconfig.so.1` / `SkFontMgr_fontconfig` linkage (`.github/workflows/linux-engine.yml` builds with `--enable-fontconfig` so CJK/non-Latin system fonts resolve through `azurose-fonts.conf`), caching it under `${XDG_CACHE_HOME:-~/.cache}/azurose/linux-engine/<engine-sha>/`, and backing up the stock `.so` for `--restore`.

## Installing and Re-applying Automatically

Download from the latest successful **Linux Engine (High-Hz VSync)** CI run (`.github/workflows/linux-engine.yml`), cache it, and install into `~/.local/opt/azurose-dev` in one command:

```sh
bash tools/linux-engine/install-patched-engine.sh --from-ci
```

After a local rebuild overwrites `~/.local/opt/azurose-dev`, re-apply offline from the local cache:

```sh
bash tools/linux-engine/install-patched-engine.sh --cached
```

To install a specific downloaded file manually:

```sh
bash tools/linux-engine/install-patched-engine.sh /path/to/libflutter_linux_gtk.so \
  --sha256 /path/to/SHA256SUMS
```

When run from a git checkout on `x86_64`:
- `packaging/linux/install.sh` automatically applies the cached patched engine (or `AZUROSE_PATCHED_ENGINE=/path/to/libflutter_linux_gtk.so`).
- `packaging/linux/install-from-ci.sh` automatically runs `install-patched-engine.sh --from-ci` on `~/.local/opt/azurose`.
- Set `AZUROSE_SKIP_HIGH_HZ_VSYNC=1` to skip applying the patch during installation.

Restore stock 60 Hz anytime:

```sh
bash tools/linux-engine/install-patched-engine.sh --restore
```

## Retirement Plan

Delete this directory and `.github/workflows/linux-engine.yml` as soon as upstream Flutter ships native Linux high-refresh-rate VSync (`#183703` / `#191245`). No Dart code, Rust crate, or public runner ABI depends on this patch.
