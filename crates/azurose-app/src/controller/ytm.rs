#[cfg(feature = "youtube-music")]
mod imp {
    use std::collections::HashSet;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::SystemTime;

    use azurose_audio::PlayTarget;
    use azurose_core::{LyricsDoc, LyricsLoader, PlayableTrack, YtmTrack};
    use azurose_linux::ytm::{
        InnertubeClient, LoadedYtmAuth, ResolvedStream, StreamResolver, StreamUrlCache,
        YtDlpResolver, YtmAuthContext, YtmAuthStatus, YtmAuthStore, YtmError, YtmRadioPage,
        YtmToolStatus, check_ytdlp_tools,
    };
    use tokio::sync::mpsc;
    use tracing::debug;

    use super::super::Coordinator;
    use super::super::listens::match_single_ytm_to_library;
    use super::super::playback::track_key_is_ytm;
    use super::super::types::{ControllerEvent, NoticeKind, RedactedString, YtmAuthUiState};
    use crate::playback::RepeatMode;

    pub(in super::super) struct YtmPendingResolve {
        pub track: YtmTrack,
        pub start_pos: f64,
        pub start_paused: bool,
        pub retried_transient: bool,
        pub resume_tracker: Option<(f64, bool)>,
        pub auth_epoch: u64,
    }

    pub(in super::super) struct YtmResolveDone {
        pub generation: u64,
        pub result: Result<ResolvedStream, YtmError>,
    }

    pub(in super::super) struct YtmPreresolveDone {
        pub video_id: String,
        pub auth_epoch: u64,
        pub result: Result<ResolvedStream, YtmError>,
    }

    /// Stamps `pending_epoch` onto `stream` so Guest and signed-in epochs share one cache-key
    /// contract, dropping stale resolves whose epoch no longer matches `current_epoch`.
    pub(in super::super) fn cache_resolved_stream_for_epoch(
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

    pub(in super::super) type YtmLyricsAuth = Option<YtmAuthContext>;

    const MAX_RADIO_BATCH: usize = 25;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(in super::super) enum YtmRadioKind {
        StartRadio,
        Autoplay,
    }

    pub(in super::super) struct YtmRadioDone {
        pub generation: u64,
        pub kind: YtmRadioKind,
        pub auth_epoch: u64,
        pub result: Result<YtmRadioPage, YtmError>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(in super::super) enum YtmAuthOp {
        StartupLoad,
        Import,
        SignOut,
        DismissReauth,
    }

    pub(in super::super) struct YtmAuthTaskDone {
        pub generation: u64,
        pub op: YtmAuthOp,
        pub result: Result<LoadedYtmAuth, YtmError>,
    }

    pub(in super::super) struct YtmState {
        pub resolver: Arc<dyn StreamResolver>,
        pub cache: StreamUrlCache,
        pub auth_context: Option<YtmAuthContext>,
        pub auth_epoch: u64,
        pub auth_import_gen: u64,
        pub auth_import_cancel: Option<Arc<AtomicBool>>,
        pub auth_import_rx: Option<mpsc::UnboundedReceiver<YtmAuthTaskDone>>,
        pub resolve_gen: u64,
        pub pending: Option<YtmPendingResolve>,
        pub resolve_cancel: Option<Arc<AtomicBool>>,
        pub resolve_rx: Option<mpsc::UnboundedReceiver<YtmResolveDone>>,
        pub preresolve_vid: Option<String>,
        pub preresolve_failed: HashSet<(String, u64)>,
        pub preresolve_cancel: Option<Arc<AtomicBool>>,
        pub preresolve_rx: Option<mpsc::UnboundedReceiver<YtmPreresolveDone>>,
        pub radio_gen: u64,
        pub radio_in_flight: Option<String>,
        pub radio_rx: Option<mpsc::UnboundedReceiver<YtmRadioDone>>,
        pub tool_probe_rx: Option<mpsc::UnboundedReceiver<YtmToolStatus>>,
        pub tool_probe_started: bool,
        pub last_js_runtime: Option<String>,
        pub listen_link_rx: Option<mpsc::UnboundedReceiver<(String, i64, Option<String>)>>,
        pub current_file_loaded: bool,
        pub eof_retried_key: Option<String>,
        pub fail_retried_key: Option<String>,
    }

    impl YtmState {
        pub fn new() -> Self {
            Self::with_resolver(Arc::new(YtDlpResolver::new()))
        }

        pub fn with_resolver(resolver: Arc<dyn StreamResolver>) -> Self {
            Self {
                resolver,
                cache: StreamUrlCache::new(),
                auth_context: None,
                auth_epoch: 0,
                auth_import_gen: 0,
                auth_import_cancel: None,
                auth_import_rx: None,
                resolve_gen: 0,
                pending: None,
                resolve_cancel: None,
                resolve_rx: None,
                preresolve_vid: None,
                preresolve_failed: HashSet::new(),
                preresolve_cancel: None,
                preresolve_rx: None,
                radio_gen: 0,
                radio_in_flight: None,
                radio_rx: None,
                tool_probe_rx: None,
                tool_probe_started: false,
                last_js_runtime: None,
                listen_link_rx: None,
                current_file_loaded: false,
                eof_retried_key: None,
                fail_retried_key: None,
            }
        }
    }

    pub(in super::super) fn dedup_radio_tracks(
        existing_queue: &[PlayableTrack],
        candidates: Vec<YtmTrack>,
        limit: usize,
    ) -> Vec<PlayableTrack> {
        let mut seen: HashSet<String> = existing_queue
            .iter()
            .filter_map(PlayableTrack::ytm_track)
            .map(|y| y.video_id.clone())
            .collect();
        let mut out = Vec::new();
        for tr in candidates {
            if out.len() >= limit {
                break;
            }
            if seen.insert(tr.video_id.clone()) {
                out.push(PlayableTrack::YouTubeMusic(tr));
            }
        }
        out
    }

    pub(in super::super) fn should_trigger_autoplay_radio(
        ytm_enabled: bool,
        autoplay_enabled: bool,
        repeat: RepeatMode,
        radio_in_flight: bool,
        queue_tracks: &[PlayableTrack],
        queue_idx: Option<usize>,
    ) -> Option<YtmTrack> {
        if !ytm_enabled || !autoplay_enabled || repeat != RepeatMode::Off || radio_in_flight {
            return None;
        }
        let idx = queue_idx?;
        if queue_tracks.len().saturating_sub(idx + 1) > 1 {
            return None;
        }
        queue_tracks.last()?.ytm_track().cloned()
    }

    /// Step (a): timed YTM lyrics (plain text kept for step (c) when no timed data exists).
    pub(in super::super) fn fetch_ytm_timed_lyrics(
        video_id: &str,
        auth: &YtmLyricsAuth,
        cancel: &AtomicBool,
    ) -> (Option<LyricsDoc>, Option<String>) {
        let res = InnertubeClient::shared().fetch_lyrics_bundle_for_video(
            video_id,
            auth.as_ref(),
            cancel,
        );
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
    pub(in super::super) fn ytm_plain_lyrics_doc(plain: &str) -> Option<LyricsDoc> {
        LyricsLoader::parse(plain, "YTM")
    }

    pub(in super::super) fn should_preresolve(pos_s: f64, duration_s: f64) -> bool {
        duration_s > 0.0
            && pos_s.is_finite()
            && (pos_s >= 5.0 || pos_s >= duration_s * 0.25 || duration_s - pos_s <= 60.0)
    }

    pub(in super::super) fn prepare_ytm_playback_failure_retry(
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

    pub(in super::super) fn is_premature_http_eof(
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
    pub(in super::super) enum ResolveOutcomeAction {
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

    pub(in super::super) fn classify_resolve_outcome(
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

    impl Coordinator {
        pub(in super::super) fn new_ytm_state() -> YtmState {
            YtmState::new()
        }

        pub(in super::super) fn is_ytm_resolving(&self) -> bool {
            self.ytm.pending.is_some()
        }

        pub(in super::super) fn on_ytm_file_loaded(&mut self) {
            self.ytm.current_file_loaded = true;
        }

        pub(in super::super) fn reset_ytm_track_flags(&mut self) {
            self.ytm.current_file_loaded = false;
            self.ytm.eof_retried_key = None;
            self.ytm.fail_retried_key = None;
            self.ytm.preresolve_failed.clear();
        }

        pub(in super::super) fn clear_ytm_current_file_loaded(&mut self) {
            self.ytm.current_file_loaded = false;
        }

        pub(in super::super) fn cancel_ytm_resolve(&mut self) {
            self.ytm.resolve_gen = self.ytm.resolve_gen.wrapping_add(1);
            if let Some(cancel) = self.ytm.resolve_cancel.take() {
                cancel.store(true, Ordering::Release);
            }
            self.ytm.resolve_rx = None;
            if self.ytm.pending.take().is_some() {
                let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
            }
        }

        pub(in super::super) fn cancel_ytm_preresolve(&mut self) {
            if let Some(cancel) = self.ytm.preresolve_cancel.take() {
                cancel.store(true, Ordering::Release);
            }
            self.ytm.preresolve_rx = None;
            self.ytm.preresolve_vid = None;
        }

        pub(in super::super) fn cancel_ytm_radio(&mut self) {
            self.ytm.radio_gen = self.ytm.radio_gen.wrapping_add(1);
            self.ytm.radio_rx = None;
            self.ytm.radio_in_flight = None;
        }

        pub(in super::super) fn shutdown_ytm(&mut self) {
            self.cancel_ytm_resolve();
            self.cancel_ytm_preresolve();
            self.cancel_ytm_radio();
            if let Some(cancel) = self.ytm.auth_import_cancel.take() {
                cancel.store(true, Ordering::Release);
            }
            self.ytm.auth_import_rx = None;
            self.ytm.tool_probe_rx = None;
            self.ytm.listen_link_rx = None;
        }

        fn spawn_ytm_auth_task<F>(&mut self, op: YtmAuthOp, work: F)
        where
            F: FnOnce(&AtomicBool) -> Result<LoadedYtmAuth, YtmError> + Send + 'static,
        {
            self.ytm.auth_import_gen = self.ytm.auth_import_gen.wrapping_add(1);
            let generation = self.ytm.auth_import_gen;
            if let Some(prev) = self.ytm.auth_import_cancel.take() {
                prev.store(true, Ordering::Release);
            }
            let cancel = Arc::new(AtomicBool::new(false));
            self.ytm.auth_import_cancel = Some(Arc::clone(&cancel));
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm.auth_import_rx = Some(rx);
            if op == YtmAuthOp::Import {
                let _ = self.ui_tx.send(ControllerEvent::YtmAuthImporting(true));
            }
            tokio::task::spawn_blocking(move || {
                let result = work(&cancel);
                let _ = tx.send(YtmAuthTaskDone {
                    generation,
                    op,
                    result,
                });
            });
        }

        fn apply_loaded_ytm_auth(&mut self, loaded: LoadedYtmAuth) -> YtmAuthUiState {
            self.ytm.auth_epoch = self.ytm.auth_epoch.wrapping_add(1).max(1);
            let epoch = self.ytm.auth_epoch;
            self.ytm.cache.clear();
            self.ytm.preresolve_failed.clear();
            let ui = match (loaded.status, loaded.context) {
                (YtmAuthStatus::SignedIn { account_hint, .. }, Some(mut ctx)) => {
                    ctx.auth_epoch = epoch;
                    self.ytm.auth_context = Some(ctx);
                    YtmAuthUiState {
                        signed_in: true,
                        account_hint,
                        needs_reauth: None,
                        auth_epoch: epoch,
                    }
                }
                (YtmAuthStatus::NeedsReauth { reason, .. }, _) => {
                    self.ytm.auth_context = None;
                    YtmAuthUiState {
                        signed_in: false,
                        account_hint: None,
                        needs_reauth: Some(reason),
                        auth_epoch: epoch,
                    }
                }
                _ => {
                    self.ytm.auth_context = None;
                    YtmAuthUiState {
                        signed_in: false,
                        account_hint: None,
                        needs_reauth: None,
                        auth_epoch: epoch,
                    }
                }
            };
            let _ = self.ui_tx.send(ControllerEvent::YtmAuthUpdated {
                ui: ui.clone(),
                context: self.ytm.auth_context.clone(),
            });
            ui
        }

        pub(in super::super) fn init_ytm_auth_startup(&mut self) {
            self.spawn_ytm_auth_task(YtmAuthOp::StartupLoad, |_| Ok(YtmAuthStore::load()));
        }

        pub(in super::super) fn import_ytm_cookies_file(&mut self, path: PathBuf) {
            self.spawn_ytm_auth_task(YtmAuthOp::Import, move |_| {
                YtmAuthStore::import_cookies_file(&path)
            });
        }

        pub(in super::super) fn import_ytm_cookies_header(&mut self, raw: RedactedString) {
            self.spawn_ytm_auth_task(YtmAuthOp::Import, move |_| {
                YtmAuthStore::import_raw_header(raw.as_str())
            });
        }

        /// Signs in from the first browser in `sources` (the chosen one first, then the other
        /// detected ones) that has a signed-in YouTube session.
        pub(in super::super) fn import_ytm_cookies_browser(
            &mut self,
            sources: Vec<azurose_core::YtmBrowserSource>,
        ) {
            let ui_tx = self.ui_tx.clone();
            self.spawn_ytm_auth_task(YtmAuthOp::Import, move |cancel| {
                YtmAuthStore::import_from_browsers(&sources, cancel).map(|(auth, used)| {
                    // Say which browser's Google account is now in use when it was not the
                    // one the user picked.
                    if let Some(picked) = sources.first().filter(|p| **p != used) {
                        let text = format!(
                            "{} had no YouTube session · signed in with {} instead",
                            picked.label(),
                            used.label()
                        );
                        tracing::info!("{text}");
                        let _ = ui_tx.send(ControllerEvent::Notice {
                            kind: NoticeKind::Info,
                            text,
                        });
                    }
                    auth
                })
            });
        }

        pub(in super::super) fn sign_out_ytm(&mut self) {
            self.spawn_ytm_auth_task(YtmAuthOp::SignOut, |_| Ok(YtmAuthStore::sign_out()));
        }

        pub(in super::super) fn dismiss_ytm_reauth_notice(&mut self) {
            self.spawn_ytm_auth_task(YtmAuthOp::DismissReauth, |_| {
                Ok(YtmAuthStore::clear_reauth_notice())
            });
        }

        pub(in super::super) fn expire_ytm_auth(&mut self, expected_epoch: u64, reason: String) {
            if expected_epoch != self.ytm.auth_epoch || self.ytm.auth_context.is_none() {
                return;
            }
            self.ytm.auth_epoch = self.ytm.auth_epoch.wrapping_add(1).max(1);
            let epoch = self.ytm.auth_epoch;
            self.ytm.auth_context = None;
            self.ytm.cache.clear();
            self.ytm.preresolve_failed.clear();
            let ui = YtmAuthUiState {
                signed_in: false,
                account_hint: None,
                needs_reauth: Some(reason.clone()),
                auth_epoch: epoch,
            };
            let _ = self.ui_tx.send(ControllerEvent::YtmAuthUpdated { ui, context: None });
            tokio::task::spawn_blocking(move || {
                let _ = YtmAuthStore::mark_needs_reauth(&reason);
            });
            self.notice(
                NoticeKind::Warn,
                "YouTube session expired · continuing in Guest mode (re-import cookies)",
            );
        }

        pub(in super::super) fn handle_ytm_auth_task_done(&mut self, done: Option<YtmAuthTaskDone>) {
            self.ytm.auth_import_rx = None;
            self.ytm.auth_import_cancel = None;
            let Some(done) = done else {
                let _ = self.ui_tx.send(ControllerEvent::YtmAuthImporting(false));
                return;
            };
            if done.generation != self.ytm.auth_import_gen {
                return;
            }
            if done.op == YtmAuthOp::Import {
                let _ = self.ui_tx.send(ControllerEvent::YtmAuthImporting(false));
            }
            match done.result {
                Ok(loaded) => {
                    let ui = self.apply_loaded_ytm_auth(loaded);
                    match done.op {
                        YtmAuthOp::Import if ui.signed_in => {
                            self.notice(
                                NoticeKind::Success,
                                "Signed in to YouTube Music".to_owned(),
                            );
                        }
                        YtmAuthOp::SignOut => {
                            self.notice(
                                NoticeKind::Info,
                                "Signed out of YouTube Music".to_owned(),
                            );
                        }
                        _ => {}
                    }
                }
                Err(YtmError::Cancelled) => {}
                Err(err) => {
                    if done.op == YtmAuthOp::Import {
                        self.notice(NoticeKind::Error, format!("YouTube sign-in failed · {err}"));
                    }
                }
            }
        }

        pub(in super::super) fn clear_ytm_runtime_state(&mut self) {
            self.cancel_ytm_resolve();
            self.cancel_ytm_preresolve();
            self.cancel_ytm_radio();
            self.ytm.cache.clear();
            self.reset_ytm_track_flags();
        }

        pub(in super::super) fn ytm_lyrics_auth(&self) -> YtmLyricsAuth {
            self.ytm.auth_context.clone()
        }

        fn spawn_ytm_radio_fetch(&mut self, seed: YtmTrack, kind: YtmRadioKind) {
            self.ytm.radio_gen = self.ytm.radio_gen.wrapping_add(1);
            let generation = self.ytm.radio_gen;
            self.ytm.radio_in_flight = Some(seed.video_id.clone());
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm.radio_rx = Some(rx);
            let auth = self.ytm.auth_context.clone();
            let auth_epoch = self.ytm.auth_epoch;
            tokio::task::spawn_blocking(move || {
                // Always seed radio via RDAMVM<vid> rather than the track's own OLAK/PL list.
                let result = InnertubeClient::shared().fetch_radio_next(
                    &seed.video_id,
                    None,
                    auth.as_ref(),
                );
                let _ = tx.send(YtmRadioDone {
                    generation,
                    kind,
                    auth_epoch,
                    result,
                });
            });
        }

        pub(in super::super) async fn start_ytm_radio(&mut self, seed: YtmTrack) {
            if !self.settings.ytm_enabled {
                self.notice(
                    NoticeKind::Warn,
                    "YouTube Music is disabled in Settings",
                );
                return;
            }
            self.play_track_list(
                vec![PlayableTrack::YouTubeMusic(seed.clone())],
                Some(0),
                Some(false),
            )
            .await;
            self.spawn_ytm_radio_fetch(seed, YtmRadioKind::StartRadio);
        }

        pub(in super::super) fn maybe_trigger_ytm_autoplay_radio(&mut self) {
            let Some(seed) = should_trigger_autoplay_radio(
                self.settings.ytm_enabled,
                self.settings.ytm_autoplay_radio,
                self.queue.repeat(),
                self.ytm.radio_in_flight.is_some(),
                self.queue.tracks(),
                self.queue.index(),
            ) else {
                return;
            };
            self.spawn_ytm_radio_fetch(seed, YtmRadioKind::Autoplay);
        }

        pub(in super::super) async fn handle_ytm_radio_done(
            &mut self,
            done: Option<YtmRadioDone>,
        ) {
            self.ytm.radio_rx = None;
            self.ytm.radio_in_flight = None;
            let Some(done) = done else {
                return;
            };
            if done.generation != self.ytm.radio_gen {
                return;
            }
            match done.result {
                Ok(page) => {
                    let tracks = dedup_radio_tracks(
                        self.queue.tracks(),
                        page.tracks,
                        MAX_RADIO_BATCH,
                    );
                    if !tracks.is_empty() {
                        let _ = self.queue.append_auto(tracks);
                        self.emit_queue();
                        self.sync_mpv_next();
                        self.sync_mpris().await;
                    }
                }
                Err(YtmError::AuthExpired) => {
                    self.expire_ytm_auth(
                        done.auth_epoch,
                        "YouTube authentication rejected".to_owned(),
                    );
                    if done.kind == YtmRadioKind::StartRadio {
                        self.notice(NoticeKind::Error, "Radio failed · authentication expired");
                    }
                }
                Err(err) => match done.kind {
                    YtmRadioKind::StartRadio => {
                        self.notice(NoticeKind::Error, format!("Radio failed · {err}"));
                    }
                    YtmRadioKind::Autoplay => {
                        debug!(error = %err, "YouTube Music autoplay radio failed");
                    }
                },
            }
        }

        pub(in super::super) fn toggle_ytm_resolving_pause(&mut self) -> bool {
            let Some(pending) = self.ytm.pending.as_mut() else {
                return false;
            };
            if self
                .queue
                .current()
                .is_none_or(|t| t.runtime_key() != pending.track.key.as_ref())
            {
                return false;
            }
            pending.start_paused = !pending.start_paused;
            self.emit_playback();
            true
        }

        pub(in super::super) fn set_ytm_resolving_paused(&mut self, paused: bool) -> bool {
            let Some(pending) = self.ytm.pending.as_mut() else {
                return false;
            };
            if self
                .queue
                .current()
                .is_none_or(|t| t.runtime_key() != pending.track.key.as_ref())
            {
                return false;
            }
            pending.start_paused = paused;
            true
        }

        pub(in super::super) fn set_ytm_resolving_seek(&mut self, sec: f64) -> bool {
            let Some(pending) = self.ytm.pending.as_mut() else {
                return false;
            };
            if self
                .queue
                .current()
                .is_none_or(|t| t.runtime_key() != pending.track.key.as_ref())
            {
                return false;
            }
            pending.start_pos = sec.max(0.0);
            true
        }

        pub(in super::super) fn cached_ytm_target(
            &self,
            ytm: &YtmTrack,
        ) -> Option<(String, PlayTarget)> {
            if !self.settings.ytm_enabled || !self.ytm.current_file_loaded {
                return None;
            }
            let cached = self.ytm.cache.get(
                &ytm.video_id,
                self.settings.ytm_quality,
                self.ytm.auth_epoch,
                SystemTime::now(),
            )?;
            Some((
                ytm.key.to_string(),
                PlayTarget::HttpStream {
                    url: cached.url.clone(),
                },
            ))
        }

        pub(in super::super) fn emit_cached_stream_info_for_current(&self) {
            let Some(PlayableTrack::YouTubeMusic(ytm)) = self.queue.current() else {
                return;
            };
            if let Some(stream) = self.ytm.cache.get(
                &ytm.video_id,
                self.settings.ytm_quality,
                self.ytm.auth_epoch,
                SystemTime::now(),
            ) {
                let _ = self.ui_tx.send(ControllerEvent::StreamInfoUpdated {
                    key: ytm.key.clone(),
                    codec: stream.acodec.clone(),
                    bitrate_kbps: stream.abr_kbps,
                    sample_rate: stream.asr_hz,
                });
            }
        }

        pub(in super::super) async fn start_ytm_track(
            &mut self,
            ytm: YtmTrack,
            start_pos: f64,
            retried_transient: bool,
            resume_tracker: Option<(f64, bool)>,
        ) {
            if !self.settings.ytm_enabled {
                self.mpv_loaded_track_id = None;
                self.is_playing = false;
                self.notice(
                    NoticeKind::Warn,
                    "YouTube Music is disabled in Settings",
                );
                self.stop_to_idle().await;
                return;
            }

            self.ytm.current_file_loaded = false;
            self.on_ytm_video_track_changed();

            if let Some(stream) = self
                .ytm
                .cache
                .get(
                    &ytm.video_id,
                    self.settings.ytm_quality,
                    self.ytm.auth_epoch,
                    SystemTime::now(),
                )
                .cloned()
            {
                let target = PlayTarget::HttpStream {
                    url: stream.url.clone(),
                };
                let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                let _ = self.ui_tx.send(ControllerEvent::StreamInfoUpdated {
                    key: ytm.key.clone(),
                    codec: stream.acodec.clone(),
                    bitrate_kbps: stream.abr_kbps,
                    sample_rate: stream.asr_hz,
                });
                self.mpv.play_target(&ytm.key, &target, start_pos);
                self.activate_playing_track_with_resume(
                    PlayableTrack::YouTubeMusic(ytm),
                    start_pos,
                    0.0,
                    stream.duration_s,
                    resume_tracker,
                )
                .await;
                return;
            }

            // Cache miss: enter `Resolving` state cleanly so old TimePos never corrupts
            // PlayStats or crossfade while yt-dlp runs (2-6 s).
            self.mpv.stop_playback();
            self.mpv_next = None;
            if resume_tracker.is_none() {
                self.finalize_listen();
                self.play_tracker.reset(None);
                self.listen_current = None;
            }
            self.mpv_loaded_track_id = None;
            self.crossfade_attempted_track_id = None;
            self.is_playing = false;
            self.position_s = start_pos.max(0.0);
            self.duration_s = ytm.duration;

            if self.ytm.preresolve_vid.as_deref() == Some(ytm.video_id.as_str()) {
                self.cancel_ytm_preresolve();
            }

            self.ytm.resolve_gen = self.ytm.resolve_gen.wrapping_add(1);
            let generation = self.ytm.resolve_gen;
            let cancel = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm.resolve_cancel = Some(Arc::clone(&cancel));
            self.ytm.resolve_rx = Some(rx);
            self.ytm.pending = Some(YtmPendingResolve {
                track: ytm.clone(),
                start_pos: start_pos.max(0.0),
                start_paused: false,
                retried_transient,
                resume_tracker,
                auth_epoch: self.ytm.auth_epoch,
            });
            self.sync_ytm_video_pending();

            let track = PlayableTrack::YouTubeMusic(ytm.clone());
            let _ = self.ui_tx.send(ControllerEvent::TrackChanged(Some(track)));
            let _ = self.ui_tx.send(ControllerEvent::LyricsUpdated {
                track_id: Some(ytm.key.to_string()),
                lyrics: None,
            });
            let _ = self
                .ui_tx
                .send(ControllerEvent::YtmResolving(Some(ytm.key.clone())));
            self.emit_playback();
            self.sync_mpris().await;

            let resolver = Arc::clone(&self.ytm.resolver);
            let video_id = ytm.video_id;
            let quality = self.settings.ytm_quality;
            let auth = self.ytm.auth_context.clone();
            tokio::task::spawn_blocking(move || {
                // The user is waiting: fast path first; pre-resolves probe for Premium.
                let result = resolver.resolve_now(&video_id, quality, auth.as_ref(), &cancel);
                let _ = tx.send(YtmResolveDone {
                    generation,
                    result,
                });
            });
        }

        pub(in super::super) async fn handle_ytm_resolve_done(
            &mut self,
            done: Option<YtmResolveDone>,
        ) {
            let Some(done) = done else {
                self.ytm.resolve_rx = None;
                self.ytm.resolve_cancel = None;
                if self.ytm.pending.take().is_some() {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                }
                return;
            };
            if done.generation != self.ytm.resolve_gen {
                return;
            }
            self.ytm.resolve_rx = None;
            self.ytm.resolve_cancel = None;
            let Some(pending) = self.ytm.pending.take() else {
                let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                return;
            };
            let current_key = self.queue.current().map(|t| t.runtime_key().to_owned());
            let action = classify_resolve_outcome(
                done.generation,
                self.ytm.resolve_gen,
                &pending,
                current_key.as_deref(),
                &done.result,
            );

            match (action, done.result) {
                (ResolveOutcomeAction::StaleDrop | ResolveOutcomeAction::Cancelled, _) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                }
                (ResolveOutcomeAction::CacheAndPlay, Ok(stream)) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                    let _ = self.ui_tx.send(ControllerEvent::StreamInfoUpdated {
                        key: pending.track.key.clone(),
                        codec: stream.acodec.clone(),
                        bitrate_kbps: stream.abr_kbps,
                        sample_rate: stream.asr_hz,
                    });
                    let dur_override = stream.duration_s;
                    let url = stream.url.clone();
                    // `resolve_now` skipped the Premium probe: a signed-in High stream below
                    // Premium bitrate is not cached, so a replay or pre-resolve can still
                    // pick the 256 kbps format.
                    let maybe_below_premium = self
                        .ytm
                        .auth_context
                        .as_ref()
                        .is_some_and(|a| a.cookies_file.is_some())
                        && stream.quality == azurose_core::YtmQuality::High
                        && stream.abr_kbps < 200;
                    if !maybe_below_premium {
                        cache_resolved_stream_for_epoch(
                            &mut self.ytm.cache,
                            self.ytm.auth_epoch,
                            pending.auth_epoch,
                            stream,
                        );
                    }

                    if !self.ensure_mpv_running() {
                        self.pending_restore_seek =
                            (pending.start_pos > 0.0).then_some(pending.start_pos);
                        self.emit_playback();
                        self.sync_mpris().await;
                        return;
                    }
                    let target = PlayTarget::HttpStream { url };
                    self.mpv
                        .play_target(&pending.track.key, &target, pending.start_pos);
                    self.activate_playing_track_with_resume(
                        PlayableTrack::YouTubeMusic(pending.track),
                        pending.start_pos,
                        0.0,
                        dur_override,
                        pending.resume_tracker,
                    )
                    .await;
                }
                (ResolveOutcomeAction::CacheAndPause, Ok(stream)) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                    let _ = self.ui_tx.send(ControllerEvent::StreamInfoUpdated {
                        key: pending.track.key.clone(),
                        codec: stream.acodec.clone(),
                        bitrate_kbps: stream.abr_kbps,
                        sample_rate: stream.asr_hz,
                    });
                    if let Some(d) = stream.duration_s.filter(|d| d.is_finite() && *d > 0.0) {
                        self.duration_s = d;
                    }
                    cache_resolved_stream_for_epoch(
                        &mut self.ytm.cache,
                        self.ytm.auth_epoch,
                        pending.auth_epoch,
                        stream,
                    );
                    self.pending_restore_seek =
                        (pending.start_pos > 0.0).then_some(pending.start_pos);
                    self.emit_playback();
                    self.sync_mpris().await;
                }
                (ResolveOutcomeAction::AuthFallbackRetry, _) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                    self.expire_ytm_auth(
                        pending.auth_epoch,
                        "YouTube session rejected during playback".to_owned(),
                    );
                    if !pending.retried_transient {
                        self.start_ytm_track(
                            pending.track,
                            pending.start_pos,
                            true,
                            pending.resume_tracker,
                        )
                        .await;
                    } else {
                        self.skip_failed_track(
                            &PlayableTrack::YouTubeMusic(pending.track),
                            "YouTube authentication rejected",
                        )
                        .await;
                    }
                }
                (ResolveOutcomeAction::StopOffline, Err(err)) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                    self.notice(NoticeKind::Error, format!("Offline · {err}"));
                    self.stop_playback_keep_track(false, false).await;
                }
                (ResolveOutcomeAction::StopToolMissing, Err(err)) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                    let _ = self.ui_tx.send(ControllerEvent::YtmToolStatus {
                        ytdlp_version: None,
                        js_runtime: self.ytm.last_js_runtime.clone(),
                    });
                    self.notice(NoticeKind::Error, err.to_string());
                    self.stop_playback_keep_track(false, false).await;
                }
                (ResolveOutcomeAction::RetryTransient, _) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                    self.start_ytm_track(
                        pending.track,
                        pending.start_pos,
                        true,
                        pending.resume_tracker,
                    )
                    .await;
                }
                (ResolveOutcomeAction::SkipPermanent, Err(err)) => {
                    let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                    self.skip_failed_track(
                        &PlayableTrack::YouTubeMusic(pending.track),
                        &err.to_string(),
                    )
                    .await;
                }
                _ => {}
            }
        }

        pub(in super::super) fn maybe_preresolve_next_ytm(&mut self, pos_s: f64) {
            if !self.settings.ytm_enabled
                || !self.is_playing
                || !should_preresolve(pos_s, self.duration_s)
            {
                return;
            }
            if self.ytm.preresolve_rx.is_some() {
                return;
            }
            let Some(next_idx) = self.queue.auto_next_index() else {
                return;
            };
            let Some(PlayableTrack::YouTubeMusic(next_ytm)) = self.queue.tracks().get(next_idx)
            else {
                return;
            };
            let auth_epoch = self.ytm.auth_epoch;
            if self
                .ytm
                .preresolve_failed
                .contains(&(next_ytm.video_id.clone(), auth_epoch))
            {
                return;
            }
            if self
                .ytm
                .cache
                .get(
                    &next_ytm.video_id,
                    self.settings.ytm_quality,
                    auth_epoch,
                    SystemTime::now(),
                )
                .is_some()
            {
                return;
            }

            let video_id = next_ytm.video_id.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm.preresolve_vid = Some(video_id.clone());
            self.ytm.preresolve_cancel = Some(Arc::clone(&cancel));
            self.ytm.preresolve_rx = Some(rx);

            let resolver = Arc::clone(&self.ytm.resolver);
            let quality = self.settings.ytm_quality;
            let auth = self.ytm.auth_context.clone();
            tokio::task::spawn_blocking(move || {
                let result = resolver.resolve(&video_id, quality, auth.as_ref(), &cancel);
                let _ = tx.send(YtmPreresolveDone {
                    video_id,
                    auth_epoch,
                    result,
                });
            });
        }

        pub(in super::super) fn handle_ytm_preresolve_done(
            &mut self,
            done: Option<YtmPreresolveDone>,
        ) {
            self.ytm.preresolve_rx = None;
            self.ytm.preresolve_cancel = None;
            let expected_vid = self.ytm.preresolve_vid.take();
            let Some(done) = done else {
                return;
            };
            if expected_vid.as_deref() != Some(done.video_id.as_str())
                || done.auth_epoch != self.ytm.auth_epoch
            {
                return;
            }
            match done.result {
                Ok(stream) => {
                    self.ytm
                        .preresolve_failed
                        .remove(&(done.video_id, done.auth_epoch));
                    if cache_resolved_stream_for_epoch(
                        &mut self.ytm.cache,
                        self.ytm.auth_epoch,
                        done.auth_epoch,
                        stream,
                    ) && self.ytm.current_file_loaded
                    {
                        self.sync_mpv_next();
                    }
                }
                Err(YtmError::Cancelled) => {}
                Err(YtmError::AuthExpired) => {
                    self.ytm
                        .preresolve_failed
                        .insert((done.video_id, done.auth_epoch));
                    self.expire_ytm_auth(
                        done.auth_epoch,
                        "YouTube session rejected during pre-resolve".to_owned(),
                    );
                }
                Err(_) => {
                    self.ytm
                        .preresolve_failed
                        .insert((done.video_id, done.auth_epoch));
                }
            }
        }

        pub(in super::super) async fn try_ytm_premature_eof_retry(&mut self) -> bool {
            let Some(PlayableTrack::YouTubeMusic(ytm)) = self.queue.current().cloned() else {
                return false;
            };
            if self.mpv.current_is_http()
                && self.position_s.is_finite()
                && self.position_s < self.duration_s - 3.0
                && let Some(resume_pos) = self.take_ytm_music_video_fallback(&ytm.key)
            {
                let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
                self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                    .await;
                return true;
            }
            if !is_premature_http_eof(
                self.mpv.current_is_http(),
                self.position_s,
                self.duration_s,
                &ytm.key,
                self.ytm.eof_retried_key.as_deref(),
            ) {
                return false;
            }
            self.ytm.eof_retried_key = Some(ytm.key.to_string());
            self.ytm.cache.invalidate_video(&ytm.video_id);
            let resume_pos = self.position_s.max(0.0);
            let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
            self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                .await;
            true
        }

        pub(in super::super) async fn try_ytm_playback_failed_retry(
            &mut self,
            track: &PlayableTrack,
        ) -> bool {
            let Some(ytm) = track.ytm_track().cloned() else {
                return false;
            };
            if let Some(resume_pos) = self.take_ytm_music_video_fallback(&ytm.key) {
                let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
                self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                    .await;
                return true;
            }
            if !prepare_ytm_playback_failure_retry(
                &mut self.ytm.cache,
                &mut self.ytm.fail_retried_key,
                self.settings.ytm_enabled,
                &ytm,
            ) {
                return false;
            }
            let resume_pos = self.position_s.max(0.0);
            let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
            self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                .await;
            true
        }

        pub(in super::super) async fn on_ytm_quality_changed(&mut self) {
            self.ytm.cache.clear();
            self.ytm.preresolve_failed.clear();
            self.cancel_ytm_preresolve();
            if let Some(PlayableTrack::YouTubeMusic(ytm)) = self.queue.current().cloned() {
                let was_playing = self.is_playing
                    || self.ytm.pending.as_ref().is_some_and(|p| !p.start_paused);
                let resume_pos = self.ytm_song_position();
                self.cancel_ytm_resolve();
                let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
                if was_playing {
                    let resume_tracker = self.play_tracker.snapshot_for_resume(&ytm.key);
                    self.start_ytm_track(ytm, resume_pos, false, resume_tracker)
                        .await;
                } else {
                    // Stay paused while dropping the old-quality mpv target so pressing Play later
                    // resolves cleanly at the new quality from `resume_pos`.
                    self.mpv.stop_playback();
                    self.mpv_next = None;
                    self.pending_restore_seek = (resume_pos > 0.0).then_some(resume_pos);
                    self.stop_playback_keep_track(false, false).await;
                    self.play_tracker.reset(None);
                    self.listen_current = None;
                }
            }
        }

        pub(in super::super) fn probe_ytm_tools_lazy(&mut self, force: bool) {
            if self.ytm.tool_probe_rx.is_some() || (!force && self.ytm.tool_probe_started) {
                return;
            }
            self.ytm.tool_probe_started = true;
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm.tool_probe_rx = Some(rx);
            tokio::task::spawn_blocking(move || {
                let _ = tx.send(check_ytdlp_tools());
            });
        }

        pub(in super::super) fn handle_ytm_tool_probe_done(
            &mut self,
            status: Option<YtmToolStatus>,
        ) {
            self.ytm.tool_probe_rx = None;
            if let Some(st) = status {
                self.ytm.last_js_runtime = st.js_runtime.clone();
                let _ = self.ui_tx.send(ControllerEvent::YtmToolStatus {
                    ytdlp_version: st.ytdlp_version,
                    js_runtime: st.js_runtime,
                });
            }
        }

        pub(in super::super) fn spawn_ytm_listen_link(&mut self, track: &PlayableTrack, start_ms: i64) {
            if !track_key_is_ytm(track.runtime_key()) || self.albums.is_empty() {
                return;
            }
            let key = track.runtime_key().to_owned();
            let title = track.title().to_owned();
            let artist = track.artist().to_owned();
            let album = track.album().to_owned();
            let duration_s = track.duration();
            let albums = Arc::clone(&self.albums);
            let (tx, rx) = mpsc::unbounded_channel();
            self.ytm.listen_link_rx = Some(rx);
            tokio::task::spawn_blocking(move || {
                let matched =
                    match_single_ytm_to_library(&title, &artist, &album, duration_s, &albums);
                let _ = tx.send((key, start_ms, matched));
            });
        }

        pub(in super::super) fn handle_ytm_listen_link_done(
            &mut self,
            msg: Option<(String, i64, Option<String>)>,
        ) {
            self.ytm.listen_link_rx = None;
            let Some((key, start_ms, matched_id)) = msg else {
                return;
            };
            if let Some((cur_track, cur_start, cur_linked)) = self.listen_current.as_mut()
                && cur_track.runtime_key() == key
                && *cur_start == start_ms
            {
                *cur_linked = matched_id;
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::Duration;

        use azurose_core::YtmQuality;

        use crate::playback::PlayTracker;

        #[test]
        fn stale_resolve_dropped_after_queue_navigation() {
            let ytm1 = YtmTrack::new(
                "dQw4w9WgXcQ",
                "Track 1",
                "Artist 1",
                "",
                180.0,
                None,
                None,
                None,
                None,
            );
            let ytm2 = YtmTrack::new(
                "Qp3b-RXtz4w",
                "Track 2",
                "Artist 2",
                "",
                200.0,
                None,
                None,
                None,
                None,
            );
            let pending = YtmPendingResolve {
                track: ytm1.clone(),
                start_pos: 0.0,
                start_paused: false,
                retried_transient: false,
                resume_tracker: None,
                auth_epoch: 1,
            };
            let ok_stream = Ok(ResolvedStream {
                video_id: ytm1.video_id.clone(),
                url: "https://r1.googlevideo.com/v".to_owned(),
                format_id: "251".to_owned(),
                acodec: "opus".to_owned(),
                abr_kbps: 140,
                asr_hz: 48000,
                duration_s: Some(180.0),
                quality: YtmQuality::High,
                auth_epoch: 0,
                expires_at: SystemTime::now() + Duration::from_secs(600),
            });

            // Generation advanced by Next/Previous -> old result MUST be dropped.
            assert_eq!(
                classify_resolve_outcome(1, 2, &pending, Some(&ytm1.key), &ok_stream),
                ResolveOutcomeAction::StaleDrop
            );
            // Even with matching generation, if queue moved away -> dropped.
            assert_eq!(
                classify_resolve_outcome(2, 2, &pending, Some(&ytm2.key), &ok_stream),
                ResolveOutcomeAction::StaleDrop
            );
            // Current track + matching generation + paused toggle -> caches without playing.
            let mut paused = pending;
            paused.start_paused = true;
            assert_eq!(
                classify_resolve_outcome(2, 2, &paused, Some(&ytm1.key), &ok_stream),
                ResolveOutcomeAction::CacheAndPause
            );
        }

        #[test]
        fn resolving_state_isolation_never_records_play_stats_and_classifies_errors() {
            let mut tracker = PlayTracker::default();
            tracker.reset(None);
            assert!(tracker.on_time_pos(50.0, 100.0, true).is_none());

            tracker.reset_at(Some("ytm:dQw4w9WgXcQ".to_owned()), 0.0, 0.0);
            let mut returned_key = None;
            for s in 1..=80 {
                if let Some(k) = tracker.on_time_pos(s as f64, 100.0, true) {
                    returned_key = Some(k);
                }
            }
            assert!(returned_key.as_deref().is_some_and(track_key_is_ytm));

            let ytm = YtmTrack::new(
                "dQw4w9WgXcQ",
                "Track",
                "Artist",
                "",
                180.0,
                None,
                None,
                None,
                None,
            );
            let pending = YtmPendingResolve {
                track: ytm.clone(),
                start_pos: 0.0,
                start_paused: false,
                retried_transient: false,
                resume_tracker: None,
                auth_epoch: 1,
            };
            assert_eq!(
                classify_resolve_outcome(
                    1,
                    1,
                    &pending,
                    Some(&ytm.key),
                    &Err(YtmError::Offline("dns".into()))
                ),
                ResolveOutcomeAction::StopOffline
            );
            assert_eq!(
                classify_resolve_outcome(
                    1,
                    1,
                    &pending,
                    Some(&ytm.key),
                    &Err(YtmError::Transient("429".into()))
                ),
                ResolveOutcomeAction::RetryTransient
            );
            let mut retried = pending;
            retried.retried_transient = true;
            assert_eq!(
                classify_resolve_outcome(
                    1,
                    1,
                    &retried,
                    Some(&ytm.key),
                    &Err(YtmError::Transient("429".into()))
                ),
                ResolveOutcomeAction::SkipPermanent
            );
        }

        #[test]
        fn premature_http_eof_retries_once_instead_of_stepping_queue() {
            let key = "ytm:dQw4w9WgXcQ";
            assert!(is_premature_http_eof(true, 45.0, 180.0, key, None));
            assert!(!is_premature_http_eof(true, 45.0, 180.0, key, Some(key)));
            assert!(!is_premature_http_eof(true, 178.5, 180.0, key, None));
            assert!(!is_premature_http_eof(false, 45.0, 180.0, key, None));
        }

        #[test]
        fn radio_dedup_skips_existing_and_caps_batch() {
            let existing = YtmTrack::new("dQw4w9WgXcQ", "A", "X", "", 100.0, None, None, None, None);
            let cand1 = existing.clone();
            let cand2 = YtmTrack::new("Qp3b-RXtz4w", "B", "Y", "", 100.0, None, None, None, None);
            let cand3 = cand2.clone();
            let cand4 = YtmTrack::new("oHg5SJYRHA0", "C", "Z", "", 100.0, None, None, None, None);
            let out = dedup_radio_tracks(
                &[PlayableTrack::YouTubeMusic(existing)],
                vec![cand1, cand2, cand3, cand4],
                1,
            );
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].ytm_track().unwrap().video_id, "Qp3b-RXtz4w");
        }

        #[test]
        fn autoplay_radio_requires_off_repeat_and_near_tail_ytm() {
            let ytm = YtmTrack::new("dQw4w9WgXcQ", "A", "X", "", 100.0, None, None, None, None);
            let q = vec![
                PlayableTrack::YouTubeMusic(ytm.clone()),
                PlayableTrack::YouTubeMusic(ytm.clone()),
                PlayableTrack::YouTubeMusic(ytm),
            ];
            assert!(should_trigger_autoplay_radio(true, true, RepeatMode::Off, false, &q, Some(0)).is_none());
            assert!(should_trigger_autoplay_radio(true, true, RepeatMode::Off, false, &q, Some(1)).is_some());
            assert!(should_trigger_autoplay_radio(true, true, RepeatMode::All, false, &q, Some(2)).is_none());
            assert!(should_trigger_autoplay_radio(true, false, RepeatMode::Off, false, &q, Some(2)).is_none());
            assert!(should_trigger_autoplay_radio(true, true, RepeatMode::Off, true, &q, Some(2)).is_none());
        }

        #[test]
        fn redacted_string_debug_hides_secret_payload() {
            let s = RedactedString::new("SAPISID=very_secret_cookie".to_owned());
            let formatted = format!("{s:?}");
            assert!(!formatted.contains("very_secret_cookie"));
            assert!(formatted.contains("<redacted>"));
        }

        #[test]
        fn guest_epoch_cache_insert_and_lookup_hits_when_auth_epoch_is_one() {
            let mut cache = StreamUrlCache::new();
            let raw = ResolvedStream {
                video_id: "dQw4w9WgXcQ".to_owned(),
                url: "https://r1.googlevideo.com/videoplayback".to_owned(),
                format_id: "251".to_owned(),
                acodec: "opus".to_owned(),
                abr_kbps: 140,
                asr_hz: 48000,
                duration_s: Some(180.0),
                quality: YtmQuality::High,
                auth_epoch: 0,
                expires_at: SystemTime::now() + Duration::from_secs(600),
            };
            // Guest startup advances auth_epoch to 1; resolver leaves stream.auth_epoch = 0.
            assert!(cache_resolved_stream_for_epoch(&mut cache, 1, 1, raw.clone()));
            assert!(
                cache
                    .get("dQw4w9WgXcQ", YtmQuality::High, 1, SystemTime::now())
                    .is_some()
            );
            // Mismatched pending epoch (auth changed mid-flight) must not pollute new epoch.
            assert!(!cache_resolved_stream_for_epoch(&mut cache, 2, 1, raw));
            assert!(
                cache
                    .get("dQw4w9WgXcQ", YtmQuality::High, 2, SystemTime::now())
                    .is_none()
            );
        }

        #[test]
        fn preresolve_failed_set_tracks_epoch_and_clears_with_ytm_state() {
            let mut ytm = YtmState::with_resolver(Arc::new(YtDlpResolver::new()));
            ytm.auth_epoch = 1;
            let key = ("dQw4w9WgXcQ".to_owned(), 1u64);
            ytm.preresolve_failed.insert(key.clone());
            assert!(ytm.preresolve_failed.contains(&key));
            assert!(!ytm.preresolve_failed.contains(&("dQw4w9WgXcQ".to_owned(), 2)));
            ytm.preresolve_failed.clear();
            assert!(ytm.preresolve_failed.is_empty());
        }

        #[test]
        fn should_preresolve_triggers_early_after_five_seconds() {
            assert!(!should_preresolve(0.0, 240.0));
            assert!(!should_preresolve(4.9, 240.0));
            assert!(should_preresolve(5.0, 240.0));
            // Short track (< 60s remaining) is eligible immediately.
            assert!(should_preresolve(0.0, 16.0));
            assert!(!should_preresolve(0.0, 0.0));
            assert!(!should_preresolve(f64::NAN, 120.0));
        }

        #[test]
        fn playback_failed_retry_evicts_cache_on_initial_and_final_failure() {
            let ytm = YtmTrack::new("dQw4w9WgXcQ", "A", "X", "", 180.0, None, None, None, None);
            let mut cache = StreamUrlCache::new();
            let make_stream = || ResolvedStream {
                video_id: ytm.video_id.clone(),
                url: "https://r1.googlevideo.com/videoplayback".to_owned(),
                format_id: "251".to_owned(),
                acodec: "opus".to_owned(),
                abr_kbps: 130,
                asr_hz: 48000,
                duration_s: Some(180.0),
                quality: YtmQuality::High,
                auth_epoch: 1,
                expires_at: SystemTime::now() + Duration::from_secs(600),
            };
            cache.insert(make_stream());
            let mut fail_retried_key = None;

            // 1st failure: evicts cache, records retry key, and allows 1 retry.
            assert!(prepare_ytm_playback_failure_retry(
                &mut cache,
                &mut fail_retried_key,
                true,
                &ytm
            ));
            assert_eq!(fail_retried_key.as_deref(), Some(ytm.key.as_ref()));
            assert!(
                cache
                    .get("dQw4w9WgXcQ", YtmQuality::High, 1, SystemTime::now())
                    .is_none()
            );

            // 2nd (final) failure after retry cached a broken URL: refuses another retry AND evicts cache.
            cache.insert(make_stream());
            assert!(!prepare_ytm_playback_failure_retry(
                &mut cache,
                &mut fail_retried_key,
                true,
                &ytm
            ));
            assert!(
                cache
                    .get("dQw4w9WgXcQ", YtmQuality::High, 1, SystemTime::now())
                    .is_none()
            );
        }
    }
}

#[cfg(not(feature = "youtube-music"))]
mod imp {
    use std::path::PathBuf;

    use azurose_audio::PlayTarget;
    use azurose_core::{LyricsDoc, PlayableTrack, YtmTrack};
    use tokio::sync::mpsc;

    use super::super::Coordinator;
    use super::super::types::{ControllerEvent, NoticeKind, RedactedString};

    pub(in super::super) struct YtmLyricsAuth;
    pub(in super::super) struct YtmResolveDone;
    pub(in super::super) struct YtmPreresolveDone;
    pub(in super::super) struct YtmRadioDone;
    pub(in super::super) struct YtmAuthTaskDone;
    pub(in super::super) struct YtmToolStatusDone;

    pub(in super::super) fn fetch_ytm_timed_lyrics(
        _video_id: &str,
        _auth: &YtmLyricsAuth,
        _cancel: &std::sync::atomic::AtomicBool,
    ) -> (Option<LyricsDoc>, Option<String>) {
        (None, None)
    }

    pub(in super::super) fn ytm_plain_lyrics_doc(_plain: &str) -> Option<LyricsDoc> {
        None
    }

    pub(in super::super) struct YtmState {
        pub resolve_rx: Option<mpsc::UnboundedReceiver<YtmResolveDone>>,
        pub preresolve_rx: Option<mpsc::UnboundedReceiver<YtmPreresolveDone>>,
        pub radio_rx: Option<mpsc::UnboundedReceiver<YtmRadioDone>>,
        pub auth_import_rx: Option<mpsc::UnboundedReceiver<YtmAuthTaskDone>>,
        pub tool_probe_rx: Option<mpsc::UnboundedReceiver<YtmToolStatusDone>>,
        pub listen_link_rx: Option<mpsc::UnboundedReceiver<(String, i64, Option<String>)>>,
    }

    impl Coordinator {
        pub(in super::super) fn new_ytm_state() -> YtmState {
            YtmState {
                resolve_rx: None,
                preresolve_rx: None,
                radio_rx: None,
                auth_import_rx: None,
                tool_probe_rx: None,
                listen_link_rx: None,
            }
        }

        pub(in super::super) fn is_ytm_resolving(&self) -> bool {
            false
        }

        pub(in super::super) fn on_ytm_file_loaded(&mut self) {}
        pub(in super::super) fn reset_ytm_track_flags(&mut self) {}
        pub(in super::super) fn clear_ytm_current_file_loaded(&mut self) {}
        pub(in super::super) fn cancel_ytm_resolve(&mut self) {}
        pub(in super::super) fn cancel_ytm_preresolve(&mut self) {}
        pub(in super::super) fn cancel_ytm_radio(&mut self) {}
        pub(in super::super) fn shutdown_ytm(&mut self) {}
        pub(in super::super) fn clear_ytm_runtime_state(&mut self) {}
        pub(in super::super) fn init_ytm_auth_startup(&mut self) {}
        pub(in super::super) fn import_ytm_cookies_file(&mut self, _path: PathBuf) {}
        pub(in super::super) fn import_ytm_cookies_header(&mut self, _raw: RedactedString) {}
        pub(in super::super) fn import_ytm_cookies_browser(
            &mut self,
            _sources: Vec<azurose_core::YtmBrowserSource>,
        ) {
        }
        pub(in super::super) fn sign_out_ytm(&mut self) {}
        pub(in super::super) fn dismiss_ytm_reauth_notice(&mut self) {}
        pub(in super::super) fn expire_ytm_auth(&mut self, _expected_epoch: u64, _reason: String) {}
        pub(in super::super) fn handle_ytm_auth_task_done(&mut self, _done: Option<YtmAuthTaskDone>) {}
        pub(in super::super) fn ytm_lyrics_auth(&self) -> YtmLyricsAuth {
            YtmLyricsAuth
        }
        pub(in super::super) async fn start_ytm_radio(&mut self, _seed: YtmTrack) {}
        pub(in super::super) fn maybe_trigger_ytm_autoplay_radio(&mut self) {}
        pub(in super::super) async fn handle_ytm_radio_done(&mut self, _done: Option<YtmRadioDone>) {}
        pub(in super::super) fn toggle_ytm_resolving_pause(&mut self) -> bool {
            false
        }
        pub(in super::super) fn set_ytm_resolving_paused(&mut self, _paused: bool) -> bool {
            false
        }
        pub(in super::super) fn set_ytm_resolving_seek(&mut self, _sec: f64) -> bool {
            false
        }

        pub(in super::super) fn cached_ytm_target(
            &self,
            _ytm: &YtmTrack,
        ) -> Option<(String, PlayTarget)> {
            None
        }

        pub(in super::super) fn emit_cached_stream_info_for_current(&self) {}

        pub(in super::super) async fn start_ytm_track(
            &mut self,
            _ytm: YtmTrack,
            _start_pos: f64,
            _retried_transient: bool,
            _resume_tracker: Option<(f64, bool)>,
        ) {
            self.mpv_loaded_track_id = None;
            self.is_playing = false;
            self.notice(
                NoticeKind::Warn,
                "Built without YouTube Music support",
            );
            let _ = self.ui_tx.send(ControllerEvent::YtmResolving(None));
        }

        pub(in super::super) async fn handle_ytm_resolve_done(
            &mut self,
            _done: Option<YtmResolveDone>,
        ) {
        }

        pub(in super::super) fn maybe_preresolve_next_ytm(&mut self, _pos_s: f64) {}

        pub(in super::super) fn handle_ytm_preresolve_done(
            &mut self,
            _done: Option<YtmPreresolveDone>,
        ) {
        }

        pub(in super::super) async fn try_ytm_premature_eof_retry(&mut self) -> bool {
            false
        }

        pub(in super::super) async fn try_ytm_playback_failed_retry(
            &mut self,
            _track: &PlayableTrack,
        ) -> bool {
            false
        }

        pub(in super::super) async fn on_ytm_quality_changed(&mut self) {}
        pub(in super::super) fn probe_ytm_tools_lazy(&mut self, _force: bool) {}

        pub(in super::super) fn handle_ytm_tool_probe_done(
            &mut self,
            _status: Option<YtmToolStatusDone>,
        ) {
        }

        pub(in super::super) fn spawn_ytm_listen_link(
            &mut self,
            _track: &PlayableTrack,
            _start_ms: i64,
        ) {
        }

        pub(in super::super) fn handle_ytm_listen_link_done(
            &mut self,
            _msg: Option<(String, i64, Option<String>)>,
        ) {
        }
    }
}

pub(super) use imp::{YtmState, fetch_ytm_timed_lyrics, ytm_plain_lyrics_doc};
