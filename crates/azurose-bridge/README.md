# azurose-bridge

The one native library (`libazurose_bridge`) behind both app faces, built on
`azurose-engine` + `azurose-core`:

- **frb (Dart)** — `src/api/`, one file per feature slice. `init` wires `MpvBackend` +
  `LinuxPlatform` on Linux and adopts a registered foreign backend elsewhere; `events`
  is the attach stream (snapshot first, then sequenced events, resync on lag); every
  list is paged and every cover crosses as a path. Generated Dart/Rust bindings are
  committed; `tools/ci/check_frb_codegen.sh` guards them (frb pinned to 2.13.0).
- **uniffi (Kotlin/Swift)** — `src/uniffi_api/` (WP6.2): the `MobilePlaybackBackend`
  foreign trait and its Rust `ForeignBackend` wrapper, the engine-singleton twins the
  Android media service drives without Dart (`engine_init`, the send family, `snapshot`,
  `engine_events`, paged browse queries, `load_settings`), and the USB (Android-only),
  DSD and R128 wrappers. Both faces funnel through `api::engine::init_bridge`, so Kotlin
  and Dart always share the one engine instance (`instance_id` / `engine_instance_id`).

The `azurose-usb` dependency is gated to `target_os = "android"`; the optional
`bindgen-cli` feature builds the host-side `uniffi-bindgen` binary used by
`tools/android/generate-uniffi-bindings.sh` (never shipped in the app library).

Key rules: never call the blocking uniffi twins from backend callbacks (they block on
the engine runtime); never edit generated bindings (`frb_generated.rs`,
`app/lib/src/rust/`, or the plugin's `uniffi/azurose_bridge/` Kotlin).
