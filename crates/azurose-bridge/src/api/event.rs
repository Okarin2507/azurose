//! The event projection: one flat, sequenced DTO per engine event.
//!
//! The engine's `Event` is a data-carrying enum. Exposing it directly would make frb generate
//! `freezed` classes, which would drag `freezed` and `build_runner` into the app — the plan
//! forbids that (§3.8, Dart rule 8). Instead every engine domain has one struct with a fieldless
//! `kind` enum and optional payloads; exactly one of [`BridgeEvent`]'s domain fields is set.
//! Events stay additive: a new engine variant adds a `kind` and an optional payload, never
//! changes an existing one (§8).
//!
//! Lists that can grow with the library never travel here: the event carries the change and a
//! generation/revision, and the UI re-queries the visible page.

use flutter_rust_bridge::frb;

use azurose_engine::protocol::event::{Event as EngineEvent, EventKind};
use azurose_engine::protocol::event::{
    audio as audio_events, collections as collections_events, engine as engine_events,
    history as history_events, library as library_events, lyrics as lyrics_events,
    platform as platform_events, settings as settings_events, tags as tags_events,
    transport as transport_events, ytm as ytm_events,
};

use crate::api::engine::{BitPerfectKind, QueueRefDto, RepeatMode, TrackRef};
use crate::api::library::RecapPeriodDto;
use crate::api::settings::SettingsDto;

pub use azurose_engine::protocol::types::{
    AudioFormat, AudioPath, DeviceOption, DirectStatus, DiscordRpcStatus, ImportFileReport,
    LyricsBatchSummary, NoticeKind, PowerProfile, RenderTier, StreamInfo, WindowAction,
    YtmAuthUiState, YtmVideoState,
};

/// One sequenced engine event.
///
/// Exactly one domain field is `Some`, except for `resync_skipped`, which says the subscriber
/// lagged and must re-attach (snapshot, then drop events at or below its `seq`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BridgeEvent {
    /// Sequence number of this event (0 for a resync marker).
    pub seq: u64,
    /// The broadcast buffer dropped this many events before the next one; re-attach.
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
    /// The "you fell behind" marker; the app must re-attach for a fresh snapshot.
    pub(crate) fn resync(skipped: u64) -> Self {
        Self {
            resync_skipped: Some(skipped),
            ..Self::default()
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

// ---------------------------------------------------------------------------------------------
// Transport, queue and now playing
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TransportEventKind {
    #[default]
    QueueChanged,
    CurrentChanged,
    PlaybackState,
    Position,
    BufferingChanged,
    AccentPaletteChanged,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransportEvent {
    pub kind: TransportEventKind,
    pub queue: Option<QueueChangedDto>,
    /// `CurrentChanged`: `None` means playback stopped / the track was cleared.
    pub current: Option<TrackRef>,
    pub playback: Option<PlaybackChangedDto>,
    pub position: Option<PositionTickDto>,
    pub buffering: Option<bool>,
    pub accent: Option<AccentDto>,
}

impl TransportEvent {
    fn new(kind: TransportEventKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

impl From<transport_events::Event> for TransportEvent {
    fn from(event: transport_events::Event) -> Self {
        use transport_events::Event as E;
        match event {
            E::QueueChanged {
                revision,
                play_next_len,
                source_len,
                play_next_pos,
                current,
                shuffle,
                repeat,
                can_next,
                can_previous,
            } => Self {
                queue: Some(QueueChangedDto {
                    revision,
                    play_next_len,
                    source_len,
                    play_next_pos,
                    current: current.map(QueueRefDto::from_engine),
                    shuffle,
                    repeat,
                    can_next,
                    can_previous,
                }),
                ..Self::new(TransportEventKind::QueueChanged)
            },
            E::CurrentChanged { track } => Self {
                current: track,
                ..Self::new(TransportEventKind::CurrentChanged)
            },
            E::PlaybackState {
                playing,
                duration_s,
                buffering,
            } => Self {
                playback: Some(PlaybackChangedDto {
                    playing,
                    duration_s,
                    buffering,
                }),
                ..Self::new(TransportEventKind::PlaybackState)
            },
            E::Position {
                position_s,
                rate,
                at_mono_ms,
            } => Self {
                position: Some(PositionTickDto {
                    position_s,
                    rate,
                    at_mono_ms,
                }),
                ..Self::new(TransportEventKind::Position)
            },
            E::BufferingChanged(buffering) => Self {
                buffering: Some(buffering),
                ..Self::new(TransportEventKind::BufferingChanged)
            },
            E::AccentPaletteChanged { palette, track_id } => Self {
                accent: Some(AccentDto {
                    palette: palette.map(PaletteDto::from),
                    track_id,
                }),
                ..Self::new(TransportEventKind::AccentPaletteChanged)
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueueChangedDto {
    pub revision: u64,
    pub play_next_len: u32,
    pub source_len: u32,
    pub play_next_pos: u32,
    pub current: Option<QueueRefDto>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub can_next: bool,
    pub can_previous: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaybackChangedDto {
    pub playing: bool,
    pub duration_s: f64,
    pub buffering: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionTickDto {
    pub position_s: f64,
    pub rate: f64,
    /// Monotonic clock (ms) the position was measured at; Dart interpolates from here.
    pub at_mono_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccentDto {
    /// `None` when the cover has no usable palette; the UI keeps the default scheme.
    pub palette: Option<PaletteDto>,
    /// The queue entry the palette belongs to, so a late result is dropped.
    pub track_id: Option<String>,
}

/// A cover palette packed as `0xRRGGBB` (Dart builds the `Color` from it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteDto {
    pub accent: u32,
    pub glow: u32,
    pub vivid: bool,
}

impl From<azurose_core::CoverPalette> for PaletteDto {
    fn from(palette: azurose_core::CoverPalette) -> Self {
        let pack = |c: [u8; 3]| (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
        Self {
            accent: pack(palette.accent),
            glow: pack(palette.glow),
            vivid: palette.vivid,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AudioEventKind {
    #[default]
    VolumeChanged,
    DevicesUpdated,
    DirectStatus,
    StreamInfo,
    ReplayGainStatus,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioEvent {
    pub kind: AudioEventKind,
    pub volume: Option<VolumeDto>,
    pub devices: Option<Vec<DeviceOption>>,
    pub direct_status: Option<DirectStatus>,
    pub stream_info: Option<StreamInfo>,
    pub replay_gain_available: Option<bool>,
}

impl AudioEvent {
    fn new(kind: AudioEventKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

impl From<audio_events::Event> for AudioEvent {
    fn from(event: audio_events::Event) -> Self {
        use audio_events::Event as E;
        match event {
            E::VolumeChanged { volume, muted } => Self {
                volume: Some(VolumeDto { volume, muted }),
                ..Self::new(AudioEventKind::VolumeChanged)
            },
            E::DevicesUpdated(devices) => Self {
                devices: Some(devices),
                ..Self::new(AudioEventKind::DevicesUpdated)
            },
            E::DirectStatus(status) => Self {
                direct_status: Some(status),
                ..Self::new(AudioEventKind::DirectStatus)
            },
            E::StreamInfoUpdated(info) => Self {
                stream_info: Some(info),
                ..Self::new(AudioEventKind::StreamInfo)
            },
            E::ReplayGainStatus { available } => Self {
                replay_gain_available: Some(available),
                ..Self::new(AudioEventKind::ReplayGainStatus)
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeDto {
    pub volume: f64,
    pub muted: bool,
}

// ---------------------------------------------------------------------------------------------
// Collections (likes, playlists, stats)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CollectionsEventKind {
    #[default]
    Updated,
    LikedChanged,
    StatsUpdated,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollectionsEvent {
    pub kind: CollectionsEventKind,
    pub liked: Option<LikedChangedDto>,
}

impl From<collections_events::Event> for CollectionsEvent {
    fn from(event: collections_events::Event) -> Self {
        use collections_events::Event as E;
        match event {
            E::Updated => Self {
                kind: CollectionsEventKind::Updated,
                liked: None,
            },
            E::LikedChanged { added, removed } => Self {
                kind: CollectionsEventKind::LikedChanged,
                liked: Some(LikedChangedDto { added, removed }),
            },
            E::StatsUpdated => Self {
                kind: CollectionsEventKind::StatsUpdated,
                liked: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LikedChangedDto {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LibraryEventKind {
    #[default]
    Changed,
    ScanProgress,
    ScanFinished,
    MissingTracks,
    CoversInvalidated,
    CoversResynced,
    AlbumsDeleteFinished,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryEvent {
    pub kind: LibraryEventKind,
    pub changed: Option<LibraryChangedDto>,
    pub scan_progress: Option<ScanProgressDto>,
    /// `ScanFinished` reports whether the pass stopped early.
    pub scan_cancelled: Option<bool>,
    pub missing_tracks: Option<MissingTracksDto>,
    /// Paths (invalidated or resynced) whose pixels must be reloaded.
    pub covers: Option<Vec<String>>,
}

impl LibraryEvent {
    fn new(kind: LibraryEventKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
}

impl From<library_events::Event> for LibraryEvent {
    fn from(event: library_events::Event) -> Self {
        use library_events::Event as E;
        match event {
            E::Changed {
                generation,
                album_count,
                track_count,
                restored_from_backup,
            } => Self {
                changed: Some(LibraryChangedDto {
                    generation,
                    album_count,
                    track_count,
                    restored_from_backup,
                }),
                ..Self::new(LibraryEventKind::Changed)
            },
            E::ScanProgress {
                phase,
                scanned,
                total,
            } => Self {
                scan_progress: Some(ScanProgressDto {
                    phase,
                    scanned,
                    total,
                }),
                ..Self::new(LibraryEventKind::ScanProgress)
            },
            E::ScanFinished { cancelled } => Self {
                scan_cancelled: Some(cancelled),
                ..Self::new(LibraryEventKind::ScanFinished)
            },
            E::MissingTracks { count, roots } => Self {
                missing_tracks: Some(MissingTracksDto {
                    count,
                    roots: path_strings(roots),
                }),
                ..Self::new(LibraryEventKind::MissingTracks)
            },
            E::CoversInvalidated(paths) => Self {
                covers: Some(path_strings(paths)),
                ..Self::new(LibraryEventKind::CoversInvalidated)
            },
            E::CoversResynced(paths) => Self {
                covers: Some(path_strings(paths)),
                ..Self::new(LibraryEventKind::CoversResynced)
            },
            E::AlbumsDeleteFinished => Self::new(LibraryEventKind::AlbumsDeleteFinished),
        }
    }
}

fn path_strings(paths: Vec<std::path::PathBuf>) -> Vec<String> {
    paths
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryChangedDto {
    pub generation: u64,
    pub album_count: u32,
    pub track_count: u32,
    pub restored_from_backup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanProgressDto {
    pub phase: String,
    pub scanned: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingTracksDto {
    pub count: usize,
    pub roots: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Tags
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TagsEventKind {
    #[default]
    Saved,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TagsEvent {
    pub kind: TagsEventKind,
    pub saved: Option<TagSavedDto>,
}

impl From<tags_events::Event> for TagsEvent {
    fn from(event: tags_events::Event) -> Self {
        use tags_events::Event as E;
        match event {
            E::Saved {
                first_path,
                written,
                failed,
            } => Self {
                kind: TagsEventKind::Saved,
                saved: Some(TagSavedDto {
                    first_path: first_path.map(|path| path.to_string_lossy().into_owned()),
                    written,
                    failed,
                }),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagSavedDto {
    pub first_path: Option<String>,
    pub written: usize,
    pub failed: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Lyrics
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LyricsEventKind {
    #[default]
    Updated,
    BatchProgress,
    BatchFinished,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LyricsEvent {
    pub kind: LyricsEventKind,
    pub updated: Option<LyricsUpdatedDto>,
    pub batch_progress: Option<LyricsBatchProgressDto>,
    pub batch_finished: Option<LyricsBatchSummary>,
}

impl From<lyrics_events::Event> for LyricsEvent {
    fn from(event: lyrics_events::Event) -> Self {
        use lyrics_events::Event as E;
        match event {
            E::Updated { track_id, lyrics } => Self {
                kind: LyricsEventKind::Updated,
                updated: Some(LyricsUpdatedDto {
                    track_id,
                    lyrics: lyrics.map(LyricsDocDto::from),
                }),
                batch_progress: None,
                batch_finished: None,
            },
            E::BatchProgress(progress) => Self {
                kind: LyricsEventKind::BatchProgress,
                updated: None,
                batch_progress: Some(LyricsBatchProgressDto {
                    job_id: progress.job_id,
                    phase: progress.phase,
                    discovered_total: progress.discovered_total,
                    processed: progress.processed,
                    current_track: progress.current_track,
                    latest: progress.latest.map(BatchLogEntryDto::from),
                }),
                batch_finished: None,
            },
            E::BatchFinished(summary) => Self {
                kind: LyricsEventKind::BatchFinished,
                updated: None,
                batch_progress: None,
                batch_finished: Some(summary),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsUpdatedDto {
    pub track_id: Option<String>,
    pub lyrics: Option<LyricsDocDto>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricsDocDto {
    pub lines: Vec<LyricLineDto>,
    pub is_synced: bool,
    /// `"LRC"` or `"TAG"`.
    pub source: String,
}

impl From<azurose_core::LyricsDoc> for LyricsDocDto {
    fn from(doc: azurose_core::LyricsDoc) -> Self {
        Self {
            lines: doc
                .lines
                .into_iter()
                .map(|line| LyricLineDto {
                    time: line.time,
                    text: line.text,
                })
                .collect(),
            is_synced: doc.is_synced,
            source: doc.source.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLineDto {
    /// Seconds, or `-1.0` for a plain (unsynced) line.
    pub time: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsBatchProgressDto {
    pub job_id: u64,
    pub phase: String,
    pub discovered_total: usize,
    pub processed: usize,
    pub current_track: String,
    pub latest: Option<BatchLogEntryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchLogEntryDto {
    pub track_label: String,
    pub outcome: BatchOutcomeDto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchOutcomeDto {
    pub kind: BatchOutcomeKind,
    /// Synced or plain lyrics text, or the failure message.
    pub text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOutcomeKind {
    Synced,
    Plain,
    Skipped,
    NotFound,
    Failed,
}

impl From<azurose_engine::protocol::types::BatchLogEntry> for BatchLogEntryDto {
    fn from(entry: azurose_engine::protocol::types::BatchLogEntry) -> Self {
        use azurose_engine::protocol::types::BatchItemOutcome as O;
        let (kind, text) = match entry.outcome {
            O::Synced(text) => (BatchOutcomeKind::Synced, Some(text)),
            O::Plain(text) => (BatchOutcomeKind::Plain, Some(text)),
            O::Skipped => (BatchOutcomeKind::Skipped, None),
            O::NotFound => (BatchOutcomeKind::NotFound, None),
            O::Failed(text) => (BatchOutcomeKind::Failed, Some(text)),
        };
        Self {
            track_label: entry.track_label,
            outcome: BatchOutcomeDto { kind, text },
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Listening history and recaps
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HistoryEventKind {
    #[default]
    ListensChanged,
    RecapDue,
    RecapReady,
    ListenImportDone,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HistoryEvent {
    pub kind: HistoryEventKind,
    pub listens_changed: Option<ListensChangedDto>,
    pub recap_due: Option<RecapPeriodDto>,
    pub recap_ready: Option<RecapReadyDto>,
    pub import_done: Option<ListenImportDoneDto>,
}

impl From<history_events::Event> for HistoryEvent {
    fn from(event: history_events::Event) -> Self {
        use history_events::Event as E;
        match event {
            E::ListensChanged { version, count } => Self {
                kind: HistoryEventKind::ListensChanged,
                listens_changed: Some(ListensChangedDto { version, count }),
                recap_due: None,
                recap_ready: None,
                import_done: None,
            },
            E::RecapDue(period) => Self {
                kind: HistoryEventKind::RecapDue,
                listens_changed: None,
                recap_due: Some(period.into()),
                recap_ready: None,
                import_done: None,
            },
            E::RecapReady { request, period } => Self {
                kind: HistoryEventKind::RecapReady,
                listens_changed: None,
                recap_due: None,
                recap_ready: Some(RecapReadyDto {
                    request,
                    period: period.into(),
                }),
                import_done: None,
            },
            E::ListenImportDone {
                files,
                added,
                duplicates,
                matched,
            } => Self {
                kind: HistoryEventKind::ListenImportDone,
                listens_changed: None,
                recap_due: None,
                recap_ready: None,
                import_done: Some(ListenImportDoneDto {
                    files,
                    added,
                    duplicates,
                    matched,
                }),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListensChangedDto {
    pub version: u64,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecapReadyDto {
    pub request: u64,
    pub period: RecapPeriodDto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenImportDoneDto {
    pub files: Vec<ImportFileReport>,
    pub added: usize,
    pub duplicates: usize,
    pub matched: usize,
}

// ---------------------------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsEventKind {
    #[default]
    Saved,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsEvent {
    pub kind: SettingsEventKind,
    /// The settings as saved; the UI replaces its copy with these.
    pub settings: Option<SettingsDto>,
}

impl From<settings_events::Event> for SettingsEvent {
    fn from(event: settings_events::Event) -> Self {
        use settings_events::Event as E;
        match event {
            E::Saved(settings) => {
                crate::api::settings::remember(&settings);
                Self {
                    kind: SettingsEventKind::Saved,
                    settings: Some(SettingsDto::from_settings(&settings)),
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// YouTube Music (always present so the bridge surface is stable; off until P10)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum YtmEventKind {
    #[default]
    Resolving,
    VideoState,
    ToolStatus,
    AuthImporting,
    AuthUpdated,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct YtmEvent {
    pub kind: YtmEventKind,
    /// `Resolving`: the track key being resolved; `None` clears.
    pub resolving: Option<String>,
    pub video: Option<YtmVideoState>,
    pub tool_status: Option<YtmToolStatusDto>,
    pub auth_importing: Option<bool>,
    pub auth: Option<YtmAuthUiState>,
}

impl From<ytm_events::Event> for YtmEvent {
    fn from(event: ytm_events::Event) -> Self {
        use ytm_events::Event as E;
        match event {
            E::Resolving(key) => Self {
                kind: YtmEventKind::Resolving,
                resolving: key,
                ..Self::default()
            },
            E::VideoState(state) => Self {
                kind: YtmEventKind::VideoState,
                video: Some(state),
                ..Self::default()
            },
            E::ToolStatus {
                ytdlp_version,
                js_runtime,
            } => Self {
                kind: YtmEventKind::ToolStatus,
                tool_status: Some(YtmToolStatusDto {
                    ytdlp_version,
                    js_runtime,
                }),
                ..Self::default()
            },
            E::AuthImporting(importing) => Self {
                kind: YtmEventKind::AuthImporting,
                auth_importing: Some(importing),
                ..Self::default()
            },
            E::AuthUpdated { ui } => Self {
                kind: YtmEventKind::AuthUpdated,
                auth: Some(ui),
                ..Self::default()
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtmToolStatusDto {
    pub ytdlp_version: Option<String>,
    pub js_runtime: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Engine-wide notices
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineEventKind {
    Notice,
    ShutdownComplete,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineEventDto {
    pub kind: EngineEventKind,
    pub notice: Option<NoticeDto>,
}

impl From<engine_events::Event> for EngineEventDto {
    fn from(event: engine_events::Event) -> Self {
        use engine_events::Event as E;
        match event {
            E::Notice { kind, text } => Self {
                kind: EngineEventKind::Notice,
                notice: Some(NoticeDto { kind, text }),
            },
            E::ShutdownComplete => Self {
                kind: EngineEventKind::ShutdownComplete,
                notice: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoticeDto {
    pub kind: NoticeKind,
    pub text: String,
}

// ---------------------------------------------------------------------------------------------
// Platform (desktop integration)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PlatformEventKind {
    #[default]
    PowerTierChanged,
    SystemColorScheme,
    TrayAvailable,
    DiscordRpcStatus,
    WindowCommand,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlatformEvent {
    pub kind: PlatformEventKind,
    pub power: Option<PowerTierDto>,
    /// `SystemColorScheme`: the desktop prefers dark.
    pub dark: Option<bool>,
    pub tray_available: Option<bool>,
    pub discord: Option<DiscordRpcStatus>,
    pub window: Option<WindowAction>,
}

impl From<platform_events::Event> for PlatformEvent {
    fn from(event: platform_events::Event) -> Self {
        use platform_events::Event as E;
        match event {
            E::PowerTierChanged { profile, tier } => Self {
                kind: PlatformEventKind::PowerTierChanged,
                power: Some(PowerTierDto { profile, tier }),
                ..Self::default()
            },
            E::SystemColorScheme { dark } => Self {
                kind: PlatformEventKind::SystemColorScheme,
                dark: Some(dark),
                ..Self::default()
            },
            E::TrayAvailable(available) => Self {
                kind: PlatformEventKind::TrayAvailable,
                tray_available: Some(available),
                ..Self::default()
            },
            E::DiscordRpcStatus(status) => Self {
                kind: PlatformEventKind::DiscordRpcStatus,
                discord: Some(status),
                ..Self::default()
            },
            E::WindowCommand(action) => Self {
                kind: PlatformEventKind::WindowCommand,
                window: Some(action),
                ..Self::default()
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerTierDto {
    pub profile: PowerProfile,
    pub tier: RenderTier,
}

// ---------------------------------------------------------------------------------------------
// Mirrored engine types
// ---------------------------------------------------------------------------------------------

#[frb(mirror(DeviceOption))]
pub struct _DeviceOption {
    pub id: String,
    pub label: String,
    pub is_direct: bool,
}

#[frb(mirror(StreamInfo))]
pub struct _StreamInfo {
    pub key: String,
    pub codec: String,
    pub bitrate_kbps: i32,
    pub sample_rate: i32,
}

#[frb(mirror(AudioFormat))]
pub struct _AudioFormat {
    pub format: String,
    pub rate: i32,
    pub channels: i32,
}

#[frb(mirror(AudioPath))]
pub struct _AudioPath {
    pub input: Option<AudioFormat>,
    pub output: Option<AudioFormat>,
}

#[frb(mirror(DirectStatus))]
pub struct _DirectStatus {
    pub audio_device: String,
    pub bit_perfect_status: String,
    pub bit_perfect_kind: BitPerfectKind,
    pub direct_active: bool,
    pub direct_volume_hint: String,
    pub audio_path: AudioPath,
    pub pw_bridge_node_id: Option<u32>,
    pub direct_mixer_control: Option<String>,
}

#[frb(mirror(ImportFileReport))]
pub struct _ImportFileReport {
    pub name: String,
    pub format: Option<String>,
    pub listens: usize,
    pub skipped: usize,
    pub error: Option<String>,
}

#[frb(mirror(LyricsBatchSummary))]
pub struct _LyricsBatchSummary {
    pub job_id: u64,
    pub total: usize,
    pub found_synced: usize,
    pub found_plain: usize,
    pub skipped: usize,
    pub not_found: usize,
    pub failed: usize,
    pub cancelled: bool,
}

#[frb(mirror(YtmVideoState))]
pub struct _YtmVideoState {
    pub key: Option<String>,
    pub available: bool,
    pub loading: bool,
    pub mv_audio: bool,
    pub shown: bool,
    pub aspect: Option<f32>,
}

#[frb(mirror(YtmAuthUiState))]
pub struct _YtmAuthUiState {
    pub signed_in: bool,
    pub account_hint: Option<String>,
    pub needs_reauth: Option<String>,
    pub auth_epoch: u64,
}

#[frb(mirror(RenderTier))]
pub struct _RenderTier {
    pub enable_animations: bool,
    pub poll_interval_ms: u64,
    pub scan_threads: usize,
}

#[frb(mirror(PowerProfile))]
pub enum _PowerProfile {
    Performance,
    PowerSaver,
    Unknown,
}

#[frb(mirror(DiscordRpcStatus))]
pub enum _DiscordRpcStatus {
    Disabled,
    WaitingForDiscord,
    Connected,
    Rejected,
}

#[frb(mirror(WindowAction))]
pub enum _WindowAction {
    Raise,
    Toggle,
    ToggleMiniPlayer,
    Quit,
}

#[frb(mirror(NoticeKind))]
pub enum _NoticeKind {
    Info,
    Success,
    Warn,
    Error,
}
