//! Flutter bridge for the Azurose engine.
//!
//! This crate is the `frb` (Dart) face of [`azurose_engine`]: it owns the process-wide engine
//! handle, forwards the sequenced event stream, and answers the paged queries the UI renders.
//! It never re-implements engine behaviour; every function either sends one
//! [`azurose_engine::Command`] or asks the engine for a page.
//!
//! # Surface
//!
//! * [`api::engine`] — `init`, `snapshot`, `events`, `shutdown` and the shared error type.
//!   `init` builds the same `MpvBackend` + `LinuxPlatform` host the CLI wires on Linux, and a
//!   silent backend elsewhere (or when the test switch asks for one). `events` is the attach
//!   contract in one call: the first stream item is the snapshot, then only newer events.
//! * [`api::player`] — transport/queue commands and the fire-and-forget `send` surface.
//! * [`api::library`] — paged album/artist/track/queue queries and search. Every list is paged,
//!   capped at [`api::engine::MAX_PAGE_ROWS`] at the bridge, and every cover crosses as a path.
//! * [`api::event`] — the event projection, one file per domain: one flat, sequenced DTO per
//!   engine event plus the `Snapshot`/`Resync` stream items, so the Dart projection store can
//!   apply a snapshot and then fold events without a second codegen step (`freezed`/
//!   `build_runner` are deliberately not used).
//! * [`api::playlists`] — custom playlists, smart playlists and the liked list.
//! * [`api::stats`] — paged play stats and the recap read.
//! * [`api::theme`] — the cover palette seed and the colour preferences the Flutter theme needs.
//! * [`api::peq`] — precomputed PEQ response points and the saved profiles.
//! * [`api::settings`] — the typed settings snapshot and save (unknown keys and PEQ data are
//!   preserved by the engine).
//! * [`uniffi_api`] — the uniffi (Kotlin/Swift) face of the same library (WP6.2): the
//!   `MobilePlaybackBackend` foreign trait, the engine singleton twins the Android media
//!   service uses without Dart, and the USB/DSD/R128 wrappers. Both faces share the one
//!   engine slot (see [`api::engine::init_bridge`]); uniffi-exported symbols live in the
//!   `azurose_bridge` namespace, disjoint from frb's.
//!
//! [`preinit`] (Linux) is the runner's pre-GTK half of the same crate: the single-instance check,
//! allocator and graphics policy, and the first-frame light/dark probe (WP4.3).
//!
//! One file per §3.8 feature slice: `api/<feature>.rs`. WP4.1 creates the empty stubs
//! (`audio`, `search`, `tags`, `ytm`) so every P5 work package owns exactly one file. The event
//! projection splits per domain under `api/event/` for the same reason.
//!
//! # Threading and panics
//!
//! Three executors exist around the bridge and none of them blocks the Dart UI thread:
//!
//! * **frb's worker pool** runs the async API calls and serialises their results. Sync wrappers
//!   (commands, `init`) return immediately.
//! * **The engine runtime** (`azurose-rt`, three workers) owns the coordinator, its blocking pool
//!   (`spawn_blocking`: pages, sorts, scans, file I/O) and the event forwarder. The bridge spawns
//!   the forwarder there through [`azurose_engine::Engine::spawn`], so it adds no runtime and no
//!   thread of its own.
//! * **The audio backend** (`MpvBackend` on Linux) owns its worker threads; events reach the
//!   engine through its sink, never through the bridge.
//!
//! `init_app` installs a panic hook that appends to `native-error.log` (D-11), so no panic is
//! silent and none crosses the FFI boundary.
//!
//! # Generated code
//!
//! `frb_generated.rs` and `app/lib/src/rust/` are produced by
//! `flutter_rust_bridge_codegen generate` (2.13.0) and committed. `tools/ci/check_frb_codegen.sh`
//! fails CI when they are stale; never edit either by hand.

pub mod api;
pub(crate) mod logging;

/// The UniFFI (Kotlin/Swift) face of the same native library (WP6.2, D-12/V-01): the
/// `MobilePlaybackBackend` foreign trait, the engine singleton twins the Android media
/// service uses without Dart, and the USB/DSD/R128 wrappers. One `libazurose_bridge` carries
/// both binding systems; their generated symbols live in disjoint namespaces.
pub mod uniffi_api;

// UniFFI scaffolding for the `azurose_bridge` namespace (the crate name, hyphens as
// underscores). Must sit at the crate root; frb's generated code uses disjoint symbol names.
uniffi::setup_scaffolding!();

/// The Linux runner's pre-GTK startup (WP4.3): single instance, allocator, graphics policy and
/// the first-frame colour scheme. Linux only; the C ABI is called from `app/linux/runner`.
#[cfg(target_os = "linux")]
pub mod preinit;

/// The Windows runner's pre-window startup (WP8.3): single instance, first-frame theme, and
/// top-level HWND registration for SMTC / COM dialogs.
#[cfg(target_os = "windows")]
#[path = "preinit_windows.rs"]
pub mod preinit;

/// The C-ABI video frame bridge for desktop Flutter pixel-buffer textures (Linux
/// `FlPixelBufferTexture` via `dlsym` and Windows `FlutterDesktopPixelBufferTexture` via
/// `GetProcAddress`; WP10.4/WP8.7). Resolved dynamically at runtime, never by link-time dependency.
pub mod video_ffi;

#[cfg(test)]
mod tests;

// Generated by frb 2.13.0. It carries its own inner `#![allow]`, but a newer clippy can still add
// lints the generator does not know about, so the whole module is exempt from warnings.
#[allow(warnings)]
mod frb_generated;
