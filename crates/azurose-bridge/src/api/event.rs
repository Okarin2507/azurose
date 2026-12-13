//! The event projection: one flat, sequenced DTO per engine event.
//!
//! The engine's `Event` is a data-carrying enum. Exposing it directly would make frb generate
//! `freezed` classes, which would drag `freezed` and `build_runner` into the app — the plan
//! forbids that (§3.8, Dart rule 8). Instead every engine domain has one struct with a fieldless
//! `kind` enum and optional payloads; exactly one of [`BridgeEvent`]'s domain fields is set.
//! Events stay additive: a new engine variant adds a `kind` and an optional payload, never
//! changes an existing one (§8).
//!
//! # Stream shape
//!
//! [`events`](crate::api::engine::events) starts each stream with `kind == Snapshot` (the full
//! state, see [`SnapshotDto`](crate::api::snapshot::SnapshotDto)) and follows with `kind == Event`
//! items whose `seq` is greater than the snapshot's. A lagging subscriber gets one
//! `kind == Resync` item that already carries the fresh snapshot. **Dart switches on
//! [`BridgeEvent::kind`] first**, then reads that item's payload; `seq == 0` never means
//! "resync".
//!
//! Lists that can grow with the library never travel here: the event carries the change and a
//! generation/revision, and the UI re-queries the visible page. Cover-path lists are capped
//! ([`MAX_COVER_PATHS`](crate::api::event::library::MAX_COVER_PATHS)); above it the event asks the
//! UI to reload every cached cover instead.
//!
//! One file per domain (§3.8): `api/event/<domain>.rs`. WP4.1 owns the split so P5 packages can
//! change their own domain without touching the projection root.

use azurose_engine::protocol::event::{Event as EngineEvent, EventKind};

use crate::api::snapshot::SnapshotDto;

pub mod audio;
pub mod collections;
pub mod engine;
pub mod history;
pub mod library;
pub mod lyrics;
pub mod platform;
pub mod settings;
pub mod tags;
pub mod transport;
pub mod ytm;

pub use audio::{
    AudioEvent, AudioEventKind, AudioFormat, AudioPath, DeviceOption, DirectStatus, StreamInfo,
    VolumeDto,
};
pub use collections::{CollectionsEvent, CollectionsEventKind, LikedChangedDto};
pub use engine::{EngineEventDto, EngineEventKind, NoticeDto, UndoAvailableDto};
pub use history::{
    HistoryEvent, HistoryEventKind, ListenImportDoneDto, ListensChangedDto, RecapReadyDto,
};
pub use library::{
    LibraryChangedDto, LibraryEvent, LibraryEventKind, MissingTracksDto, ScanProgressDto,
};
pub use lyrics::{
    BatchLogEntryDto, BatchOutcomeDto, BatchOutcomeKind, LyricLineDto, LyricsBatchProgressDto,
    LyricsDocDto, LyricsEvent, LyricsEventKind, LyricsUpdatedDto,
};
pub use platform::{
    DiscordRpcStatus, PlatformEvent, PlatformEventKind, PowerTierDto, RenderTier, WindowAction,
};
pub use settings::{SettingsEvent, SettingsEventKind};
pub use tags::{TagSavedDto, TagsEvent, TagsEventKind};
pub use transport::{
    AccentDto, PaletteDto, PlaybackChangedDto, PositionTickDto, QueueChangedDto, TransportEvent,
    TransportEventKind,
};
pub use ytm::{YtmAuthUiState, YtmEvent, YtmEventKind, YtmToolStatusDto, YtmVideoState};

pub use azurose_engine::protocol::types::{ImportFileReport, LyricsBatchSummary, NoticeKind};

/// What one [`BridgeEvent`] item is.
///
/// Dart switches on this first. `Event` carries one domain payload; `Snapshot` and `Resync`
/// carry the full [`SnapshotDto`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BridgeEventKind {
    /// One sequenced engine event; exactly one domain field is `Some`.
    #[default]
    Event,
    /// The stream's first item: apply the snapshot before folding any event.
    Snapshot,
    /// The subscriber lagged; the bridge already re-attached and the item carries a fresh
    /// snapshot. Apply it and continue. `resync_skipped` counts the dropped events.
    Resync,
    /// The engine stopped before this subscription could attach (or while it was attaching).
    /// There is no state to apply: the app exits cleanly. `engine` carries `ShutdownComplete`.
    EngineStopped,
}

/// One item of the attach stream.
///
/// For `Event`, exactly one domain field is `Some`. For `Snapshot` and `Resync`, `snapshot` is
/// `Some` and `seq` is the snapshot's sequence number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BridgeEvent {
    /// What this item is: read this before any payload field.
    pub kind: BridgeEventKind,
    /// Sequence number of the event, or of the snapshot for `Snapshot`/`Resync`.
    pub seq: u64,
    /// `Snapshot`/`Resync`: the full state to apply.
    pub snapshot: Option<SnapshotDto>,
    /// `Resync`: how many events the broadcast buffer dropped before the re-attach.
    pub resync_skipped: Option<u64>,

    pub transport: Option<TransportEvent>,
    pub audio: Option<AudioEvent>,
    pub collections: Option<CollectionsEvent>,
    pub library_events: Option<LibraryEvent>,
    pub tags: Option<TagsEvent>,
    pub lyrics: Option<LyricsEvent>,
    pub history: Option<HistoryEvent>,
    pub settings: Option<SettingsEvent>,
    pub ytm: Option<YtmEvent>,
    pub engine: Option<EngineEventDto>,
    pub platform: Option<PlatformEvent>,
}

impl BridgeEvent {
    /// The stream's first item: the state to apply before any event.
    pub(crate) fn snapshot(snapshot: &azurose_engine::protocol::Snapshot) -> Self {
        Self {
            kind: BridgeEventKind::Snapshot,
            seq: snapshot.seq,
            snapshot: Some(SnapshotDto::from_engine(snapshot)),
            ..Self::default()
        }
    }

    /// The re-attach marker; it already carries the fresh snapshot.
    pub(crate) fn resync(
        skipped: u64,
        snapshot: &azurose_engine::protocol::Snapshot,
    ) -> Self {
        Self {
            kind: BridgeEventKind::Resync,
            resync_skipped: Some(skipped),
            ..Self::snapshot(snapshot)
        }
    }

    /// The engine is already stopped: the only item this subscription will ever see.
    ///
    /// It is not an error, so Dart can take its `engineStopped` path (flush done, quit) instead of
    /// the "engine disconnected / retry" surface. `seq` is 0 because there is no state to order.
    pub(crate) fn engine_stopped() -> Self {
        Self {
            kind: BridgeEventKind::EngineStopped,
            engine: Some(crate::api::event::engine::EngineEventDto {
                kind: crate::api::event::engine::EngineEventKind::ShutdownComplete,
                notice: None,
                undo: None,
                expired_token: None,
            }),
            ..Self::base(0)
        }
    }

    fn base(seq: u64) -> Self {
        Self {
            seq,
            ..Self::default()
        }
    }
}

impl From<EngineEvent> for BridgeEvent {
    fn from(event: EngineEvent) -> Self {
        let seq = event.seq;
        let mut bridge = Self::base(seq);
        match event.kind {
            EventKind::Transport(kind) => bridge.transport = Some(kind.into()),
            EventKind::Audio(kind) => bridge.audio = Some(kind.into()),
            EventKind::Collections(kind) => bridge.collections = Some(kind.into()),
            EventKind::Library(kind) => bridge.library_events = Some(kind.into()),
            EventKind::Tags(kind) => bridge.tags = Some(kind.into()),
            EventKind::Lyrics(kind) => bridge.lyrics = Some(kind.into()),
            EventKind::History(kind) => bridge.history = Some(kind.into()),
            EventKind::Settings(kind) => bridge.settings = Some(kind.into()),
            EventKind::Ytm(kind) => bridge.ytm = Some(kind.into()),
            EventKind::Engine(kind) => bridge.engine = Some(kind.into()),
            EventKind::Platform(kind) => bridge.platform = Some(kind.into()),
        }
        bridge
    }
}
