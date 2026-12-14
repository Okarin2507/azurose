//! Play stats pages and listening recaps.
//!
//! Stats can hold one row per library track, so the bridge pages them like any other list
//! ([`MAX_PAGE_ROWS`]); a host that renders the whole table asks for successive pages. The recap
//! read returns the summary the engine computed for a request id (small, bounded).

use azurose_engine::protocol::Command;
use azurose_engine::protocol::command::history;
use flutter_rust_bridge::frb;

pub use azurose_core::listens::recap::{Bucket, Persona, RankedAlbum, RankedArtist, RankedTrack};
pub use azurose_core::listens::{Listen, ListenSource};

use crate::api::engine::{engine, send_or_closed, BridgeError, MAX_PAGE_ROWS};

pub use azurose_engine::protocol::query::TrackPlayStat;

/// One page of play counters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsPage {
    pub items: Vec<TrackPlayStat>,
    pub offset: u32,
    /// Rows in the whole stats table, before `offset`/`limit`.
    pub total: u32,
    /// Stats generation this page was computed from.
    pub generation: u64,
}

/// One page of play counters, in track-id order.
///
/// `limit` is clamped to [`MAX_PAGE_ROWS`]. The engine still assembles its full in-memory stats
/// payload for the read; the bridge only hands Dart one page, so the FFI payload stays bounded.
pub async fn stats(offset: u32, limit: u32) -> Result<StatsPage, BridgeError> {
    let snapshot = engine()?.stats().await?;
    let total = snapshot.rows.len() as u32;
    let start = (offset as usize).min(snapshot.rows.len());
    let take = (limit.min(MAX_PAGE_ROWS)) as usize;
    let end = start.saturating_add(take).min(snapshot.rows.len());
    Ok(StatsPage {
        items: snapshot.rows[start..end].to_vec(),
        offset,
        total,
        generation: snapshot.generation,
    })
}

/// The summary of a `compute_recap` request once `RecapReady` arrived; `None` before that.
pub async fn recap(request: u64) -> Result<Option<RecapSummaryDto>, BridgeError> {
    let summary = engine()?.recap(request).await?;
    Ok(summary.map(RecapSummaryDto::from_engine))
}

/// Asks the engine to aggregate `period` off-thread (`History::ComputeRecap`, WP5.7).
///
/// The summary is cached under `request` and announced with `History::RecapReady`; the host then
/// reads it with [`recap`]. Fire-and-forget like every command: the ready event is the answer.
pub fn compute_recap(request: u64, period: RecapPeriodDto) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::History(history::Command::ComputeRecap {
            request,
            period: period.into(),
        }),
    )
}

/// Marks a monthly/yearly recap as shown (`History::MarkRecapSeen`, WP5.7) so the engine
/// does not offer it again automatically.
pub fn mark_recap_seen(period: RecapPeriodDto) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::History(history::Command::MarkRecapSeen(period.into())),
    )
}

/// Merges listening history from provider export files (`History::ImportListens`):
/// the settings screen's and the Stats menu's import action.
pub fn import_listens(paths: Vec<String>) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::History(history::Command::ImportListens {
            paths: paths.into_iter().map(std::path::PathBuf::from).collect(),
        }),
    )
}

/// Writes the whole listening history to `dest` as JSON Lines or CSV
/// (`History::ExportListens`).
pub fn export_listens(dest: String, csv: bool) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::History(history::Command::ExportListens {
            dest: dest.into(),
            csv,
        }),
    )
}

/// How many listens the history store holds: the count the clear-history confirmation names,
/// because `clear_listens` deletes every one of them (not the distinct-track stats rows).
pub async fn listens_count() -> Result<u32, BridgeError> {
    Ok(engine()?.listens_count().await?)
}

/// Deletes the whole listening history (`History::ClearListens` with no source filter).
///
/// Irreversible: the settings screen confirms with the listen count first (UX_SPEC §8.3).
pub fn clear_listens() -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::History(history::Command::ClearListens { source: None }),
    )
}

/// Deletes only the listens imported from one source (`History::ClearListens` with a filter,
/// WP5.7): the Stats History tab's per-source remove action. Local listens stay.
///
/// Irreversible: the Stats screen confirms with the source's listen count first.
pub fn clear_listens_from(source: ListenSource) -> Result<(), BridgeError> {
    send_or_closed(
        &engine()?,
        Command::History(history::Command::ClearListens {
            source: Some(source),
        }),
    )
}

/// A recap period. `kind` decides which of `year` / `month` matter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecapPeriodKind {
    Month,
    Year,
    ThisWeek,
    Last4Weeks,
    Last6Months,
    Lifetime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecapPeriodDto {
    pub kind: RecapPeriodKind,
    pub year: i32,
    /// `1..=12`, only for `Month`.
    pub month: u32,
}

impl From<azurose_core::listens::RecapPeriod> for RecapPeriodDto {
    fn from(period: azurose_core::listens::RecapPeriod) -> Self {
        use azurose_core::listens::RecapPeriod as P;
        match period {
            P::Month { year, month } => Self {
                kind: RecapPeriodKind::Month,
                year,
                month,
            },
            P::Year(year) => Self {
                kind: RecapPeriodKind::Year,
                year,
                month: 0,
            },
            P::ThisWeek => Self {
                kind: RecapPeriodKind::ThisWeek,
                year: 0,
                month: 0,
            },
            P::Last4Weeks => Self {
                kind: RecapPeriodKind::Last4Weeks,
                year: 0,
                month: 0,
            },
            P::Last6Months => Self {
                kind: RecapPeriodKind::Last6Months,
                year: 0,
                month: 0,
            },
            P::Lifetime => Self {
                kind: RecapPeriodKind::Lifetime,
                year: 0,
                month: 0,
            },
        }
    }
}

impl From<RecapPeriodDto> for azurose_core::listens::RecapPeriod {
    fn from(dto: RecapPeriodDto) -> Self {
        use azurose_core::listens::RecapPeriod as P;
        match dto.kind {
            RecapPeriodKind::Month => P::Month {
                year: dto.year,
                // A malformed month (0 or > 12) clamps to January; the host only sends
                // months its picker offered, so this is a defensive bound, not a path.
                month: dto.month.clamp(1, 12),
            },
            RecapPeriodKind::Year => P::Year(dto.year),
            RecapPeriodKind::ThisWeek => P::ThisWeek,
            RecapPeriodKind::Last4Weeks => P::Last4Weeks,
            RecapPeriodKind::Last6Months => P::Last6Months,
            RecapPeriodKind::Lifetime => P::Lifetime,
        }
    }
}

/// One month of the "top tracks per month" chart.
#[derive(Debug, Clone, PartialEq)]
pub struct RecapMonthDto {
    /// 1..=12.
    pub month: u32,
    pub track: RankedTrack,
}

/// One listen source and how many listens came from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecapSourceDto {
    pub source: ListenSource,
    pub listens: u32,
}

/// The recap summary, with arrays instead of fixed-size tuples for easy Dart use.
#[derive(Debug, Clone, PartialEq)]
pub struct RecapSummaryDto {
    pub period: Option<RecapPeriodDto>,
    pub from_ms: i64,
    pub to_ms: i64,
    pub listens: u32,
    pub total_ms: u64,
    pub distinct_tracks: u32,
    pub distinct_artists: u32,
    pub distinct_albums: u32,
    pub top_tracks: Vec<RankedTrack>,
    pub top_artists: Vec<RankedArtist>,
    pub top_albums: Vec<RankedAlbum>,
    /// Milliseconds per local hour of day (24 entries).
    pub hours: Vec<u64>,
    /// Milliseconds per weekday, Monday first (7 entries).
    pub weekdays: Vec<u64>,
    pub buckets: Vec<Bucket>,
    pub busiest_day: Option<Bucket>,
    pub active_days: u32,
    pub longest_streak_days: u32,
    pub new_artists: u32,
    pub first_listen: Option<RankedTrack>,
    pub first_listen_ts: Option<i64>,
    pub monthly_top: Vec<RecapMonthDto>,
    pub prev_total_ms: Option<u64>,
    pub persona: Persona,
    pub sources: Vec<RecapSourceDto>,
    pub recent: Vec<Listen>,
}

impl RecapSummaryDto {
    fn from_engine(summary: azurose_core::listens::RecapSummary) -> Self {
        Self {
            period: summary.period.map(RecapPeriodDto::from),
            from_ms: summary.from_ms,
            to_ms: summary.to_ms,
            listens: summary.listens,
            total_ms: summary.total_ms,
            distinct_tracks: summary.distinct_tracks,
            distinct_artists: summary.distinct_artists,
            distinct_albums: summary.distinct_albums,
            top_tracks: summary.top_tracks,
            top_artists: summary.top_artists,
            top_albums: summary.top_albums,
            hours: summary.hours.to_vec(),
            weekdays: summary.weekdays.to_vec(),
            buckets: summary.buckets,
            busiest_day: summary.busiest_day,
            active_days: summary.active_days,
            longest_streak_days: summary.longest_streak_days,
            new_artists: summary.new_artists,
            first_listen: summary.first_listen,
            first_listen_ts: summary.first_listen_ts,
            monthly_top: summary
                .monthly_top
                .into_iter()
                .map(|(month, track)| RecapMonthDto { month, track })
                .collect(),
            prev_total_ms: summary.prev_total_ms,
            persona: summary.persona,
            sources: summary
                .sources
                .into_iter()
                .map(|(source, listens)| RecapSourceDto { source, listens })
                .collect(),
            recent: summary.recent,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Mirrored engine / core types
// ---------------------------------------------------------------------------------------------

#[frb(mirror(TrackPlayStat))]
pub struct _TrackPlayStat {
    pub track_id: String,
    pub plays: u32,
    pub last_played_ms: i64,
}

#[frb(mirror(RankedTrack))]
pub struct _RankedTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub id: Option<String>,
    pub plays: u32,
    pub ms: u64,
}

#[frb(mirror(RankedArtist))]
pub struct _RankedArtist {
    pub name: String,
    pub plays: u32,
    pub ms: u64,
    pub sample_id: Option<String>,
    pub sample_title: String,
    pub sample_album: String,
}

#[frb(mirror(RankedAlbum))]
pub struct _RankedAlbum {
    pub title: String,
    pub artist: String,
    pub id: Option<String>,
    pub plays: u32,
    pub ms: u64,
}

#[frb(mirror(Bucket))]
pub struct _Bucket {
    pub start_ms: i64,
    pub ms: u64,
    pub plays: u32,
}

#[frb(mirror(Persona))]
pub enum _Persona {
    NightOwl,
    EarlyBird,
    Loyalist,
    Explorer,
    Marathoner,
    Eclectic,
}

#[frb(mirror(ListenSource))]
pub enum _ListenSource {
    Local,
    Spotify,
    AppleMusic,
    LastFm,
    ListenBrainz,
    YouTubeMusic,
}

#[frb(mirror(Listen))]
pub struct _Listen {
    pub ts: i64,
    pub ms: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub dur: u32,
    pub id: Option<String>,
    pub vid: Option<String>,
    pub src: ListenSource,
}
