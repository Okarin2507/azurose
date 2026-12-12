//! The engine protocol: commands, sequenced events and the attach snapshot.
//!
//! This module is the only public data surface of the engine. It is plain Rust with no player,
//! platform or UI types, so the bridge (P4) can expose it directly.
//!
//! * [`command`] — [`Command`], grouped in domain submodules.
//! * [`event`] — [`Event`] and [`EventKind`], grouped in the same domains.
//! * [`snapshot`] — [`Snapshot`], the attach state with its `seq`.
//! * [`types`] — ids and payload value types shared by all three.

pub mod command;
pub mod event;
pub mod snapshot;
pub mod types;

pub use command::Command;
pub use event::{Event, EventKind};
pub use snapshot::{
    AudioSnapshot, LibraryMeta, PlaybackSnapshot, QueueSnapshot, Snapshot, SourceSummary,
};
pub use types::{
    AudioFormat, AudioPath, BatchItemOutcome, BatchLogEntry, BitPerfectKind, DeviceOption,
    DirectStatus, DiscordRpcStatus, ImportFileReport, LyricProviders, LyricSaveMode,
    LyricsBatchProgress, LyricsBatchSummary, NoticeKind, PlaybackTickMode, PlaylistExportTarget,
    PowerProfile, QueueRef, QueueScope, RedactedString, RenderTier, RepeatMode, SourceDescriptor,
    SourceKind, StreamInfo, TrackRef, WindowAction, YtmAuthUiState, YtmVideoState,
};
