//! YTM state, off-thread result types and the pure classification helpers.
//!
//! Port of `legacy/desktop-iced/src/controller/ytm.rs` (the state/helper half).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use azurose_core::{LyricsDoc, LyricsLoader, YtmTrack, is_valid_video_id};
use azurose_online::ytm::{
    InnertubeClient, LoadedYtmAuth, ResolvedStream, StreamResolver, StreamUrlCache,
    YtmAuthContext, YtmError, YtmRadioPage, YtmToolStatus, download_ytm_artwork_bytes,
    resolve_ytm_art_path, save_ytm_art,
};
use tokio::sync::mpsc;

use crate::protocol::types::{NoticeKind, RepeatMode, YtmAuthUiState};

pub(crate) type YtmLyricsAuth = Option<YtmAuthContext>;

pub(crate) struct YtmPendingResolve {
    pub track: YtmTrack,
    pub start_pos: f64,
    pub start_paused: bool,
    pub retried_transient: bool,
    pub resume_tracker: Option<(f64, bool)>,
    pub auth_epoch: u64,
}

pub(crate) struct YtmResolveDone {
    pub generation: u64,
    pub result: Result<ResolvedStream, YtmError>,
}

pub(crate) struct YtmPreresolveDone {
    pub preresolve_gen: u64,
    pub video_id: String,
    pub auth_epoch: u64,
    pub result: Result<ResolvedStream, YtmError>,
}

pub(crate) struct YtmRadioDone {
    pub generation: u64,
    pub kind: YtmRadioKind,
    pub auth_epoch: u64,
    pub result: Result<YtmRadioPage, YtmError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum YtmRadioKind {
    StartRadio,
    Autoplay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum YtmAuthOp {
    StartupLoad,
    Import,
    SignOut,
    DismissReauth,
}

pub(crate) struct YtmAuthTaskDone {
    pub generation: u64,
    pub op: YtmAuthOp,
    pub result: Result<LoadedYtmAuth, YtmError>,
    /// A user-facing note produced off-thread (e.g. a browser fallback used).
    pub notice: Option<(NoticeKind, String)>,
}

/// Every YTM worker result, routed through one channel and emitted by the coordinator.
pub(crate) enum YtmMsg {
    Resolve(YtmResolveDone),
    Preresolve(YtmPreresolveDone),
    Radio(YtmRadioDone),
    Auth(YtmAuthTaskDone),
    ToolProbe(Option<YtmToolStatus>),
    ListenLink(Option<(String, i64, Option<String>)>),
    ArtCached {
        track_key: String,
        video_id: String,
        cached: bool,
    },
}

pub(crate) struct YtmState {
    pub resolver: Arc<dyn StreamResolver>,
    pub cache: StreamUrlCache,
    pub auth_context: Option<YtmAuthContext>,
    pub auth_epoch: u64,
    pub auth_ui: YtmAuthUiState,
    pub auth_importing: bool,
    pub auth_import_gen: u64,
    pub auth_import_cancel: Option<Arc<AtomicBool>>,
    pub resolve_gen: u64,
    pub pending: Option<YtmPendingResolve>,
    pub resolve_cancel: Option<Arc<AtomicBool>>,
    pub preresolve_gen: u64,
    pub preresolve_vid: Option<String>,
    pub preresolve_quality: Option<azurose_core::YtmQuality>,
    pub preresolve_auth_epoch: u64,
    pub promoted_preresolve_gen: Option<u64>,
    pub preresolve_failed: HashSet<(String, u64)>,
    pub preresolve_cancel: Option<Arc<AtomicBool>>,
    pub player_warm_cancel: Option<Arc<AtomicBool>>,
    pub radio_gen: u64,
    pub radio_in_flight: Option<String>,
    pub tool_probe_in_flight: bool,
    pub tool_probe_started: bool,
    pub last_js_runtime: Option<String>,
    pub current_file_loaded: bool,
    pub eof_retried_key: Option<String>,
    pub fail_retried_key: Option<String>,
    pub art_in_flight: HashSet<String>,
    pub msg_rx: Option<mpsc::UnboundedReceiver<YtmMsg>>,
    msg_tx: mpsc::UnboundedSender<YtmMsg>,
}

impl YtmState {
    pub(crate) fn auth_ui(&self) -> YtmAuthUiState {
        self.auth_ui.clone()
    }

    pub(crate) fn auth_importing(&self) -> bool {
        self.auth_importing
    }

    /// The key of the track a resolver is currently working on, if any.
    pub(crate) fn resolving_key(&self) -> Option<String> {
        self.pending
            .as_ref()
            .map(|pending| pending.track.key.to_string())
    }

    pub(crate) fn new() -> Self {
        Self::with_resolver(azurose_online::ytm::shared_resolver())
    }

    pub(crate) fn with_resolver(resolver: Arc<dyn StreamResolver>) -> Self {
        let (msg_tx, msg_rx) = mpsc::unbounded_channel();
        Self {
            resolver,
            cache: StreamUrlCache::new(),
            auth_context: None,
            auth_epoch: 0,
            auth_ui: YtmAuthUiState::default(),
            auth_importing: false,
            auth_import_gen: 0,
            auth_import_cancel: None,
            resolve_gen: 0,
            pending: None,
            resolve_cancel: None,
            preresolve_gen: 0,
            preresolve_vid: None,
            preresolve_quality: None,
            preresolve_auth_epoch: 0,
            promoted_preresolve_gen: None,
            preresolve_failed: HashSet::new(),
            preresolve_cancel: None,
            player_warm_cancel: None,
            radio_gen: 0,
            radio_in_flight: None,
            tool_probe_in_flight: false,
            tool_probe_started: false,
            last_js_runtime: None,
            current_file_loaded: false,
            eof_retried_key: None,
            fail_retried_key: None,
            art_in_flight: HashSet::new(),
            msg_rx: Some(msg_rx),
            msg_tx,
        }
    }

    pub(crate) fn sender(&self) -> mpsc::UnboundedSender<YtmMsg> {
        self.msg_tx.clone()
    }
}

pub(crate) fn dedup_radio_tracks<'a>(
    existing_queue: impl IntoIterator<Item = &'a azurose_core::PlayableTrack>,
    candidates: Vec<YtmTrack>,
    limit: usize,
) -> Vec<azurose_core::PlayableTrack> {
    let mut seen: HashSet<String> = existing_queue
        .into_iter()
        .filter_map(azurose_core::PlayableTrack::ytm_track)
        .map(|y| y.video_id.clone())
        .collect();
    let mut out = Vec::new();
    for tr in candidates {
        if out.len() >= limit {
            break;
        }
        if seen.insert(tr.video_id.clone()) {
            out.push(azurose_core::PlayableTrack::YouTubeMusic(tr));
        }
    }
    out
}

pub(crate) fn should_trigger_autoplay_radio(
    ytm_enabled: bool,
    autoplay_enabled: bool,
    repeat: RepeatMode,
    radio_in_flight: bool,
    pending_after_current: Option<usize>,
    last_source_track: Option<&azurose_core::PlayableTrack>,
) -> Option<YtmTrack> {
    if !ytm_enabled || !autoplay_enabled || repeat != RepeatMode::Off || radio_in_flight {
        return None;
    }
    if pending_after_current? > 1 {
        return None;
    }
    last_source_track?.ytm_track().cloned()
}

/// Step (a): timed YTM lyrics (plain text kept for step (c) when no timed data exists).
pub(crate) fn fetch_ytm_timed_lyrics(
    video_id: &str,
    auth: &YtmLyricsAuth,
    cancel: &AtomicBool,
) -> (Option<LyricsDoc>, Option<String>) {
    let res =
        InnertubeClient::shared().fetch_lyrics_bundle_for_video(video_id, auth.as_ref(), cancel);
    let doc = res.timed.and_then(|t| {
        let label = match t.source.as_deref() {
            Some(s) if s.eq_ignore_ascii_case("musixmatch") => "YouTube Music \u{b7} Musixmatch",
            _ => "YouTube Music",
        };
        LyricsLoader::parse(&t.lrc, label)
    });
    (doc, res.plain)
}

/// Step (c): plain YTM lyrics already fetched in step (a).
pub(crate) fn ytm_plain_lyrics_doc(plain: &str) -> Option<LyricsDoc> {
    LyricsLoader::parse(plain, "YTM")
}

pub(crate) fn should_preresolve(pos_s: f64, duration_s: f64) -> bool {
    duration_s > 0.0
        && pos_s.is_finite()
        && (pos_s >= 1.5 || pos_s >= duration_s * 0.25 || duration_s - pos_s <= 60.0)
}

pub(crate) fn prepare_ytm_playback_failure_retry(
    cache: &mut StreamUrlCache,
    fail_retried_key: &mut Option<String>,
    ytm_enabled: bool,
    ytm: &YtmTrack,
) -> bool {
    // Evict even on the final give-up failure so returning to this track resolves fresh.
    cache.invalidate_video(&ytm.video_id);
    if !ytm_enabled || fail_retried_key.as_deref() == Some(ytm.key.as_ref()) {
        return false;
    }
    *fail_retried_key = Some(ytm.key.to_string());
    true
}

pub(crate) fn is_premature_http_eof(
    is_http: bool,
    pos_s: f64,
    duration_s: f64,
    cur_key: &str,
    already_retried_key: Option<&str>,
) -> bool {
    is_http
        && duration_s > 0.0
        && pos_s.is_finite()
        && pos_s < duration_s - 3.0
        && already_retried_key != Some(cur_key)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ResolveOutcomeAction {
    StaleDrop,
    CacheAndPlay,
    CacheAndPause,
    Cancelled,
    AuthFallbackRetry,
    StopOffline,
    StopToolMissing,
    RetryTransient,
    SkipPermanent,
}

pub(crate) fn classify_resolve_outcome(
    done_gen: u64,
    current_gen: u64,
    pending: &YtmPendingResolve,
    current_queue_key: Option<&str>,
    result: &Result<ResolvedStream, YtmError>,
) -> ResolveOutcomeAction {
    if done_gen != current_gen || current_queue_key != Some(pending.track.key.as_ref()) {
        return ResolveOutcomeAction::StaleDrop;
    }
    match result {
        Ok(_) if pending.start_paused => ResolveOutcomeAction::CacheAndPause,
        Ok(_) => ResolveOutcomeAction::CacheAndPlay,
        Err(YtmError::Cancelled) => ResolveOutcomeAction::Cancelled,
        Err(YtmError::AuthExpired) => ResolveOutcomeAction::AuthFallbackRetry,
        Err(YtmError::Offline(_)) => ResolveOutcomeAction::StopOffline,
        Err(YtmError::ToolMissing(_)) => ResolveOutcomeAction::StopToolMissing,
        Err(YtmError::Transient(_)) if !pending.retried_transient => {
            ResolveOutcomeAction::RetryTransient
        }
        Err(_) => ResolveOutcomeAction::SkipPermanent,
    }
}

/// Stamps `pending_epoch` onto `stream` so Guest and signed-in epochs share one cache-key
/// contract, dropping stale resolves whose epoch no longer matches `current_epoch`.
pub(crate) fn cache_resolved_stream_for_epoch(
    cache: &mut StreamUrlCache,
    current_epoch: u64,
    pending_epoch: u64,
    mut stream: ResolvedStream,
) -> bool {
    if pending_epoch != current_epoch {
        return false;
    }
    stream.auth_epoch = pending_epoch;
    cache.insert(stream);
    true
}

/// Resolves or downloads + caches square 512 px artwork for a YTM `video_id` into `ytm-art/`.
/// Tries the track's Innertube `artwork_url` first, then falls back to `i.ytimg.com` (`hqdefault`)
/// so restored queue entries or thumbnail-less tracks still get a cover and dynamic accent.
pub(crate) fn download_and_cache_ytm_art(
    video_id: &str,
    artwork_url: Option<&str>,
) -> Option<PathBuf> {
    if !is_valid_video_id(video_id) {
        return None;
    }
    if let Some(existing) = resolve_ytm_art_path(video_id, true) {
        return Some(existing);
    }
    if let Some(url) = artwork_url
        && let Ok(bytes) = download_ytm_artwork_bytes(url)
        && let Ok(path) = save_ytm_art(video_id, true, &bytes)
    {
        return Some(path);
    }
    let fallback = format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg");
    if artwork_url != Some(fallback.as_str())
        && let Ok(bytes) = download_ytm_artwork_bytes(&fallback)
        && let Ok(path) = save_ytm_art(video_id, true, &bytes)
    {
        return Some(path);
    }
    None
}
