//! Consolidated engine integration test suite sharing a single `MockBackend` harness and
//! process-global `APP_DIR_LOCK`. Process-isolated tests (`engine_init`, `early_signal_shutdown`,
//! `double_signal`) remain separate integration binaries.

#[path = "../support/mock.rs"]
mod mock;
#[path = "../support/harness.rs"]
mod harness;
#[path = "../support/undo.rs"]
mod support;

mod backend_events;
mod closed_attach;
mod coded_status;
mod library_roots;
mod library_undo;
mod mobile_crossfade;
mod mobile_gapless;
mod online_commands;
mod output_switch;
mod playlist_undo;
mod queue_undo;
mod queue_undo_invalidation;
