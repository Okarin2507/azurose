//! WP1.4: one native library that exports BOTH a flutter_rust_bridge API (`api`, for Dart)
//! and a uniffi API with a foreign trait (`engine`, for the Kotlin MediaSessionService).
pub mod api;
pub mod engine;
mod frb_generated;

uniffi::setup_scaffolding!();
