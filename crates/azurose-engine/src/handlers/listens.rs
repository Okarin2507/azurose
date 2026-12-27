//! Listening history: the in-order disk writer, listen finalisation, recap jobs and imports.
//!
//! Port of `legacy/desktop-iced/src/controller/listens.rs`. The persist worker coalesces to the
//! latest message per type, which would drop listen appends, so history writes have their own
//! worker ([`crate::listen_writer`]) that handles every message in order.
//!
//! All events are emitted by the coordinator: the off-thread import, recap and export tasks send
//! [`ListenMsg`]s instead of protocol events.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use azurose_core::listens::recap::{self, RecapPeriod, RecapSummary};
use azurose_core::listens::time::{month_key, to_local};
use azurose_core::listens::{Listen, ListenSource, ListenStore};
use azurose_core::{AppSettings, CoverPaths, PlayableTrack, listen_art_cache};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

mod imports;

use crate::coordinator::Coordinator;
use crate::listen_writer::ListenWriterMsg;
use crate::protocol::command::history::Command as HistoryCommand;
use crate::protocol::event::{self as event, EventKind};
use crate::protocol::types::{NoticeCode, NoticeKind, NoticeParam};
use imports::ListenImportDone;

pub(crate) enum ListenMsg {
    ImportDone(ListenImportDone),
    /// A recap job finished: the summary is cached under `request` before `RecapReady` is emitted.
    RecapReady {
        request: u64,
        period: RecapPeriod,
        summary: Box<RecapSummary>,
    },
    Notice {
        kind: NoticeKind,
        text: String,
        code: Option<NoticeCode>,
        params: Vec<NoticeParam>,
    },
}

/// How many computed recaps stay cached for the recap query.
const RECAP_CACHE: usize = 8;

/// Caches one computed summary, evicting only the oldest entry when the cache is full.
///
/// Recomputing an id that is already cached refreshes it without duplicating its key in the
/// eviction order.
fn cache_recap(
    recaps: &mut HashMap<u64, RecapSummary>,
    order: &mut VecDeque<u64>,
    request: u64,
    summary: RecapSummary,
) {
    if recaps.remove(&request).is_some() {
        order.retain(|id| *id != request);
    }
    while recaps.len() >= RECAP_CACHE {
        let Some(oldest) = order.pop_front() else {
            break;
        };
        recaps.remove(&oldest);
    }
    recaps.insert(request, summary);
    order.push_back(request);
}

pub(crate) struct ListenState {
    /// Listening history (copy-on-write: recap jobs hold clones while plays keep landing).
    pub(crate) store: Arc<ListenStore>,
    /// Track whose listen is being tracked, its wall-clock start in ms, and optional linked local id.
    pub(crate) current: Option<(PlayableTrack, i64, Option<String>)>,
    pub(crate) msg_rx: Option<mpsc::UnboundedReceiver<ListenMsg>>,
    msg_tx: mpsc::UnboundedSender<ListenMsg>,
    /// The history loads in its own task so startup does not wait for it.
    pub(crate) load_rx: Option<mpsc::UnboundedReceiver<ListenStore>>,
    pub(crate) loaded: bool,
    /// Local listens finalised before the history loaded (written once it did).
    pub(crate) pending: Vec<Listen>,
    /// History commands that arrived before the load completed.
    pub(crate) deferred: Vec<HistoryCommand>,
    /// `ListensCount` queries parked until the history has loaded (the store is empty
    /// until then, so answering early would report 0 listens about to be deleted).
    pub(crate) pending_counts: Vec<oneshot::Sender<u32>>,
    /// `Some` while an import merges off-thread: local waits here for the merged store.
    pub(crate) import_buffer: Option<Vec<Listen>>,
    /// Bumped by every clear; an import started before it is discarded.
    pub(crate) epoch: u64,
    /// Last recap announced to the UI (announced once until it is marked seen).
    pub(crate) last_due: Option<RecapPeriod>,
    /// Summaries computed by `ComputeRecap`, by request id (the recap query reads them).
    pub(crate) recaps: HashMap<u64, RecapSummary>,
    /// The recap keys in insertion order, so hitting [`RECAP_CACHE`] evicts the oldest one.
    pub(crate) recap_order: VecDeque<u64>,
}

pub(crate) fn apply_recap_seen(settings: &mut AppSettings, period: RecapPeriod, now: i64) -> bool {
    if period.bounds(now, None).1 > now {
        return false;
    }
    match period {
        RecapPeriod::Month { year, month }
            if month_key(year, month) > settings.recap_seen_month =>
        {
            settings.recap_seen_month = month_key(year, month);
            true
        }
        RecapPeriod::Year(y) if y > settings.recap_seen_year => {
            settings.recap_seen_year = y;
            true
        }
        _ => false,
    }
}

impl ListenState {
    pub(crate) fn start() -> Self {
        let (msg_tx, msg_rx) = mpsc::unbounded_channel();
        let (load_tx, load_rx) = mpsc::unbounded_channel();
        tokio::task::spawn_blocking(move || {
            let _ = load_tx.send(ListenStore::load());
        });
        Self {
            store: Arc::new(ListenStore::new()),
            current: None,
            msg_rx: Some(msg_rx),
            msg_tx,
            load_rx: Some(load_rx),
            loaded: false,
            pending: Vec::new(),
            deferred: Vec::new(),
            pending_counts: Vec::new(),
            import_buffer: None,
            epoch: 0,
            last_due: None,
            recaps: HashMap::new(),
            recap_order: VecDeque::new(),
        }
    }

    /// Answers parked `ListensCount` queries once the history is loaded; before that the
    /// store is still empty and any count would be a lie (the clear-history dialog names
    /// this number before deleting everything).
    pub(crate) fn answer_pending_counts(&mut self) {
        if !self.loaded {
            return;
        }
        let count = self.store.len() as u32;
        for reply in std::mem::take(&mut self.pending_counts) {
            let _ = reply.send(count);
        }
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `AZUROSE_RECAP` dev override: `month`, `year`, `YYYY` or `YYYY-MM`.
pub(crate) fn dev_recap_period(spec: &str, now: i64) -> Option<RecapPeriod> {
    let n = to_local(now);
    let spec = spec.trim();
    match spec {
        "month" => Some(if n.month == 1 {
            RecapPeriod::Month {
                year: n.year - 1,
                month: 12,
            }
        } else {
            RecapPeriod::Month {
                year: n.year,
                month: n.month - 1,
            }
        }),
        "year" => Some(RecapPeriod::Year(n.year - 1)),
        _ => {
            if let Some((y, m)) = spec.split_once('-') {
                let (y, m) = (y.parse::<i32>().ok()?, m.parse::<u32>().ok()?);
                (1..=12)
                    .contains(&m)
                    .then_some(RecapPeriod::Month { year: y, month: m })
            } else {
                spec.parse::<i32>().ok().map(RecapPeriod::Year)
            }
        }
    }
}

impl Coordinator {
    /// Remembers the track whose listen is being tracked (start = wall clock minus position).
    pub(crate) fn begin_listen(&mut self, track: &PlayableTrack, pos_s: f64) {
        let start = now_ms() - (pos_s.max(0.0) * 1000.0) as i64;
        let linked = track.local_id().map(str::to_owned);
        self.listens.current = Some((track.clone(), start, linked));
        if track.is_ytm() {
            self.spawn_ytm_listen_link(track, start);
        }
    }

    /// Records the listen of the track that is about to be replaced, if its play was counted.
    /// Must run before every `play_tracker.reset`/`reset_at`.
    pub(crate) fn finalize_listen(&mut self) {
        let Some((id, heard)) = self.play_tracker.take_finished() else {
            return;
        };
        let Some((track, start, linked_id)) = self.listens.current.take() else {
            return;
        };
        if track.runtime_key() != id || !self.settings.listening_stats {
            return;
        }
        let listen = Listen {
            ts: start,
            ms: (heard.max(0.0) * 1000.0) as u32,
            title: track.title().to_owned(),
            artist: track.artist().to_owned(),
            album: track.album().to_owned(),
            dur: (track.duration().max(0.0) * 1000.0) as u32,
            id: linked_id,
            vid: track.ytm_track().map(|y| y.video_id.clone()),
            src: ListenSource::Local,
        };
        if let Some(vid) = listen.vid.as_deref()
            && listen.id.is_none()
            && !self.shutting_down
            && let Some(art_id) =
                listen_art_cache::listen_art_id(&listen.artist, &listen.album, &listen.title)
        {
            let src_path = CoverPaths::ytm_art_path(vid);
            tokio::task::spawn_blocking(move || {
                if listen_art_cache::resolve_listen_art_path(&art_id).is_none()
                    && let Ok(bytes) = std::fs::read(&src_path)
                {
                    let _ = listen_art_cache::save_listen_art(&art_id, &bytes);
                }
            });
        }
        if !self.listens.loaded {
            // The history is still loading: keep the listen in memory and write it once the
            // loaded store is in place (appending first would be double-counted by the load).
            self.listens.pending.push(listen);
            return;
        }
        let _ = self.listen_tx.send(ListenWriterMsg::Append(listen.clone()));
        if let Some(buf) = self.listens.import_buffer.as_mut() {
            // An import is merging a snapshot off-thread: touching the shared store now would
            // clone all of it on the coordinator. The listen joins the store when it returns.
            buf.push(listen);
            return;
        }
        Arc::make_mut(&mut self.listens.store).push_local(listen);
        self.emit_listens_changed();
        self.check_recap_due();
    }

    pub(crate) fn emit_listens_changed(&self) {
        self.emit(EventKind::History(event::history::Event::ListensChanged {
            version: self.listens.store.version(),
            count: self.listens.store.len(),
        }));
    }

    pub(crate) async fn flush_listens(&mut self) {
        // Quitting before the history loaded: the buffered listens still reach disk (append-only).
        for l in std::mem::take(&mut self.listens.pending) {
            let _ = self.listen_tx.send(ListenWriterMsg::Append(l));
        }
        let (done_tx, done_rx) = tokio::sync::oneshot::channel();
        if self.listen_tx.send(ListenWriterMsg::Flush(done_tx)).is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(2), done_rx).await;
        }
    }

    /// Offers a monthly/yearly recap when one is due and the settings allow it.
    /// The same period is announced once (the UI keeps it and retries opening it itself).
    pub(crate) fn check_recap_due(&mut self) {
        if !self.listens.loaded || !(self.settings.listening_stats && self.settings.recap_popups) {
            return;
        }
        if let Some(period) = recap::recap_due(
            &self.listens.store,
            now_ms(),
            &self.settings.recap_seen_month,
            self.settings.recap_seen_year,
        ) && self.listens.last_due != Some(period)
        {
            self.listens.last_due = Some(period);
            self.emit(EventKind::History(event::history::Event::RecapDue(period)));
        }
    }

    /// Startup: `AZUROSE_RECAP` forces a recap, otherwise the normal due check runs.
    pub(crate) fn check_recap_at_startup(&mut self) {
        if let Ok(spec) = std::env::var("AZUROSE_RECAP") {
            match dev_recap_period(&spec, now_ms()) {
                Some(period) => {
                    info!(?period, "AZUROSE_RECAP forces a recap");
                    self.emit(EventKind::History(event::history::Event::RecapDue(period)));
                    return;
                }
                None => warn!(spec, "Ignoring unrecognised AZUROSE_RECAP value"),
            }
        }
        self.check_recap_due();
    }

    /// Runs a history command, or parks it until the history has loaded.
    pub(crate) fn route_listen_command(&mut self, cmd: HistoryCommand) {
        if !self.listens.loaded {
            self.listens.deferred.push(cmd);
            return;
        }
        self.run_listen_command(cmd);
    }

    fn run_listen_command(&mut self, cmd: HistoryCommand) {
        match cmd {
            // The summary is aggregated off-thread and cached under `request` before `RecapReady`
            // is emitted; the recap query returns it without recomputing (WP3.5).
            HistoryCommand::ComputeRecap { request, period } => {
                let store = Arc::clone(&self.listens.store);
                let tx = self.listens.msg_tx.clone();
                tokio::task::spawn_blocking(move || {
                    let summary = recap::summarize(&store, period, now_ms());
                    let _ = tx.send(ListenMsg::RecapReady {
                        request,
                        period,
                        summary: Box::new(summary),
                    });
                });
            }
            HistoryCommand::ImportListens { paths } => self.start_import_listens(paths),
            HistoryCommand::ExportListens { dest, csv } => self.export_listens(dest, csv),
            HistoryCommand::ClearListens { source } => self.clear_listens(source),
            HistoryCommand::MarkRecapSeen(period) => self.mark_recap_seen(period),
        }
    }

    /// The history finished loading: install it, apply what happened meanwhile, run parked
    /// commands and do the startup recap check.
    pub(crate) fn handle_listens_loaded(&mut self, store: Option<ListenStore>) {
        self.listens.load_rx = None;
        if self.listens.loaded {
            return;
        }
        // A panicked loader closes the channel: carry on with an empty history.
        self.listens.store = Arc::new(store.unwrap_or_default());
        self.listens.loaded = true;
        let store = Arc::make_mut(&mut self.listens.store);
        for l in std::mem::take(&mut self.listens.pending) {
            store.push_local(l.clone());
            let _ = self.listen_tx.send(ListenWriterMsg::Append(l));
        }
        self.emit_listens_changed();
        // Parked count queries answer with the loaded (plus pre-load local) total, before
        // any deferred command such as a clear runs.
        self.listens.answer_pending_counts();
        for cmd in std::mem::take(&mut self.listens.deferred) {
            self.run_listen_command(cmd);
        }
        self.check_recap_at_startup();
    }

    pub(crate) async fn handle_listens_msg(&mut self, msg: Option<ListenMsg>) {
        match msg {
            Some(ListenMsg::ImportDone(done)) => self.handle_listen_import_done(done),
            Some(ListenMsg::RecapReady {
                request,
                period,
                summary,
            }) => {
                // Cache before emitting: a host that sees `RecapReady` and asks for the summary
                // must find it. At the cap only the oldest summary is evicted; the one the host
                // just asked for is never dropped.
                cache_recap(
                    &mut self.listens.recaps,
                    &mut self.listens.recap_order,
                    request,
                    *summary,
                );
                self.emit(EventKind::History(event::history::Event::RecapReady {
                    request,
                    period,
                }));
            }
            Some(ListenMsg::Notice {
                kind,
                text,
                code,
                params,
            }) => self.notice_coded(kind, text, code, params),
            None => self.listens.msg_rx = None,
        }
    }

    pub(crate) fn mark_recap_seen(&mut self, period: RecapPeriod) {
        if !apply_recap_seen(&mut self.settings, period, now_ms()) {
            return;
        }
        self.save_settings_async();
        self.emit(EventKind::Settings(event::settings::Event::Saved(
            Box::new(self.settings.clone()),
        )));
        self.listens.last_due = None;
        self.check_recap_due();
    }

    /// Re-announces a pending recap when the feature is switched back on.
    pub(crate) fn recheck_recap_setting(&mut self) {
        self.listens.last_due = None;
        self.check_recap_due();
    }
}

#[cfg(test)]
mod tests;
