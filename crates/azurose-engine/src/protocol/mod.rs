//! The engine protocol: commands, sequenced events and the attach snapshot.
//!
//! This module is the only public data surface of the engine. It is plain Rust with no player,
//! platform or UI types, so the bridge (P4) can expose it directly.
//!
//! * [`command`] — [`Command`], grouped in domain submodules.
//! * [`event`] — [`Event`] and [`EventKind`], grouped in the same domains.
//! * [`snapshot`] — [`Snapshot`], the attach state with its `seq`.
//! * [`query`] — the paged queries and small reads ([`Page`], [`SearchResults`], …), the state the
//!   snapshot leaves out.
//! * [`types`] — ids and payload value types shared by all three.

pub mod command;
pub mod notice;
pub mod event;
pub mod query;
pub mod query_ytm;
pub mod snapshot;
pub mod types;

pub use command::Command;
pub use event::{Event, EventKind};
pub use query::{
    AlbumFilter, AlbumSummary, ArtistSummary, CollectionsSnapshot, LinkImportSource, MAX_ALBUM_HITS,
    MAX_ARTIST_HITS, MAX_PAGE_LIMIT, MAX_QUEUE_PAGE_LIMIT, MAX_TRACK_HITS, MatchedRemoteTrack,
    OnlineCoverCandidate, OnlineLookupError, OnlineLyricCandidate, OnlineLyricsQuery, Page,
    PlaylistHit, PlaylistLinkImportError, QueryError, QueueItem, QueueSection,
    RemotePlaylistPreview, SearchResults, SearchTruncation, StatsSnapshot, TrackPlayStat,
    TrackScope, TrackSummary, UnmatchedRemoteTrack,
};
pub use query_ytm::{
    YtmAlbumCard, YtmArtistCard, YtmArtistDetail, YtmCollectionDetail, YtmFeed, YtmLibrary,
    YtmPlaylistCard, YtmQueryError, YtmSearchFilter, YtmSearchResults, YtmShelf, YtmShelfItem,
};
pub use snapshot::{
    AudioSnapshot, LibraryMeta, PlaybackSnapshot, QueueSnapshot, Snapshot, SourceSummary,
};
pub use types::{
    ArtistPictureInfo, AudioFormat, AudioPath, BatchItemOutcome, BatchLogEntry, BitPerfectKind,
    BitPerfectReason,
    DeviceOption, DirectStatus, DiscordRpcStatus, ImportFileReport, LyricProviders, LyricSaveMode,
    LyricsBatchProgress, LyricsBatchSummary, LyricsSaveTarget, NoticeCode, NoticeKind,
    NoticeParam, PlaybackTickMode,
    PlaylistExportTarget, PowerProfile, QueueRef, QueueScope, RedactedString, RenderTier,
    RepeatMode, SourceDescriptor, SourceKind, StreamInfo, TrackRef, WindowAction, YtmAuthUiState,
    YtmVideoState,
};
