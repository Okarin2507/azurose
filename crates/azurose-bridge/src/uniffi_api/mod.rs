//! The uniffi (Kotlin/Swift) face of the one native library (WP6.2, plan §3.2/§8, D-12/V-01).
//!
//! `libazurose_bridge` carries both binding systems: frb for Dart (`crate::api`, untouched by
//! anything here — generation scans `crate::api` only) and uniffi for the platform services.
//! Nothing service-facing goes through Dart: the Android media service calls this module
//! directly, including from `onDestroy`-adjacent paths where no Flutter engine exists.
//!
//! * [`engine`] — the singleton twins (`engine_init`, `engine_register_backend`, `send`
//!   family, `snapshot`, `engine_events`, paged browse queries, `load_settings`,
//!   `track_by_id`) plus `engine_backend_event`. All funnel into the frb face's one engine
//!   slot, so Kotlin-init and Dart-init return the same engine instance.
//! * [`backend`] — `MobilePlaybackBackend`, the foreign trait mirroring
//!   `azurose_core::backend::PlaybackBackend`, and `ForeignBackend`, the Rust wrapper the
//!   engine drives. [`backend_types`] + [`backend_output`] own the payloads and conversions.
//! * [`events`] — the `EngineEventSink` snapshot forwarder behind `engine_events`.
//! * [`usb`] / [`usb_dto`] — the Android-only userspace USB audio driver wrappers
//!   (`#[cfg(target_os = "android")]`, following the gated `azurose-usb` dependency).
//! * [`dsd`] — the DSD -> PCM decimator; [`replaygain`] — the streaming R128 analyzer for
//!   the Android `MediaCodec` PCM path (ADR 0003 R1).
//! * [`library_feed`] — the Android library source (WP6.4): the `UriOpener` foreign trait
//!   and the pushed MediaStore/SAF snapshot (`engine_set_library_feed`), plus
//!   `engine_apply_replay_gain` for platform-measured loudness.
//! * [`library_roots`] — where the iOS library folders are in this run (ADR 0002); not compiled
//!   for Android.
//!
//! The `WP6.2` uniffi backlog in `docs/android/ffi-classification.md` names every item above
//! except the queue-edit twins (immediate neighbours of `send` that `MediaSession` custom
//! commands need) and `artists_page` (the same one-liner as `albums_page`).
//!
//! Kotlin bindings are generated from the Android build of this library by
//! `tools/android/generate-uniffi-bindings.sh` into the platform plugin; the generated file
//! is committed and must be regenerated whenever this module's surface changes.

pub mod backend;
pub mod backend_event;
pub mod backend_output;
pub mod backend_types;
pub mod dsd;
pub mod engine;
pub mod events;
pub mod library_feed;
#[cfg(not(target_os = "android"))]
pub mod library_roots;
#[cfg(not(target_os = "android"))]
pub mod pcm_decoder;
pub mod library_types;
pub mod replaygain;
pub mod types;

#[cfg(target_os = "android")]
pub mod usb;
#[cfg(target_os = "android")]
pub mod usb_dto;
