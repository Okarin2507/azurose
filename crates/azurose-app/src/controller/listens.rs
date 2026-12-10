//! Listening history: the in-order disk writer, listen finalisation, recap jobs and imports.
//!
//! The persist worker coalesces to the latest message per type, which would drop listen appends,
//! so history writes have their own worker ([`spawn_listen_writer`]) that handles every message
//! in order.

use std::collections::HashMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use azurose_core::listens::import::{self, ParsedFile};
use azurose_core::listens::recap::{self, RecapPeriod};
use azurose_core::listens::time::{month_key, to_local};
use azurose_core::listens::{Listen, ListenSource, ListenStore, MergeReport, norm_key};
use azurose_core::{AppSettings, CoverPaths, PlayableTrack, listen_art_cache};
use azurose_linux::{LocalTrackRef, RemoteTrack, match_remote_tracks_many};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

use super::Coordinator;
use super::types::{ControllerCommand, ControllerEvent, ImportFileReport, NoticeKind};

pub(super) enum ListenWriterMsg {
    Append(Listen),
    SaveYears(Arc<ListenStore>, Vec<i32>),
    Clear,
    Flush(oneshot::Sender<()>),
}

/// Result of the off-thread part of an import, handed back to the coordinator for the merge.
pub(super) struct ListenImportDone {
    files: Vec<ImportFileReport>,
    /// The snapshot with the import merged in (built off the coordinator).
    merged: ListenStore,
    report: MergeReport,
    matched: usize,
    /// `Coordinator::listens_epoch` when the import started; a clear since then discards it.
    epoch: u64,
}

pub(super) fn spawn_listen_writer() -> mpsc::UnboundedSender<ListenWriterMsg> {
    let (tx, mut rx) = mpsc::unbounded_channel::<ListenWriterMsg>();
    tokio::task::spawn_blocking(move || {
        let dir = ListenStore::dir();
        while let Some(msg) = rx.blocking_recv() {
            match msg {
                ListenWriterMsg::Append(l) => {
                    if let Err(e) = ListenStore::append_to_disk(&dir, &l) {
                        warn!(error = %e, "Appending a listen failed");
                    }
                }
                ListenWriterMsg::SaveYears(store, years) => {
                    if let Err(e) = store.save_years(&dir, &years) {
                        warn!(error = %e, "Saving listen history failed");
                    }
                }
                ListenWriterMsg::Clear => {
                    if let Err(e) = ListenStore::clear(&dir) {
                        warn!(error = %e, "Clearing listen history failed");
                    }
                }
                ListenWriterMsg::Flush(done) => {
                    let _ = done.send(());
                }
            }
        }
    });
    tx
}

pub(super) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `AZUROSE_RECAP` dev override: `month`, `year`, `YYYY` or `YYYY-MM`.
fn dev_recap_period(spec: &str, now: i64) -> Option<RecapPeriod> {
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

fn parse_files(paths: &[PathBuf]) -> (Vec<ImportFileReport>, Vec<Listen>) {
    let mut files = Vec::new();
    let mut all = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        match import::parse_path(path) {
            Ok(ParsedFile {
                format,
                listens,
                skipped,
            }) => {
                files.push(ImportFileReport {
                    name,
                    format: Some(format.label().to_owned()),
                    listens: listens.len(),
                    skipped,
                    error: None,
                });
                all.extend(listens);
            }
            Err(e) => files.push(ImportFileReport {
                name,
                format: None,
                listens: 0,
                skipped: 0,
                error: Some(e.to_string()),
            }),
        }
    }
    (files, all)
}

/// Matches a single live YouTube Music track against the user's local library off-thread.
#[cfg(feature = "youtube-music")]
pub(super) fn match_single_ytm_to_library(
    title: &str,
    artist: &str,
    album: &str,
    duration_s: f64,
    albums: &[azurose_core::Album],
) -> Option<String> {
    if albums.is_empty() {
        return None;
    }
    let local: Vec<LocalTrackRef> = albums
        .iter()
        .flat_map(|a| {
            a.tracks.iter().map(|t| LocalTrackRef {
                id: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                duration_s: t.duration,
            })
        })
        .collect();
    let remote = [RemoteTrack {
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration_s: (duration_s.is_finite() && duration_s > 0.0).then_some(duration_s),
        video_id: None,
    }];
    match_remote_tracks_many(&remote, &local)
        .into_iter()
        .next()
        .flatten()
}

/// Sets `id` on listens that match a library track; returns how many were newly linked.
fn link_to_library(listens: &mut [Listen], local: &[LocalTrackRef]) -> usize {
    if local.is_empty() {
        return 0;
    }
    let mut keys: HashMap<(String, String, String), usize> = HashMap::new();
    let mut remote: Vec<RemoteTrack> = Vec::new();
    let mut slot: Vec<Option<usize>> = Vec::with_capacity(listens.len());
    for l in listens.iter() {
        if l.id.is_some() {
            slot.push(None);
            continue;
        }
        let key = (norm_key(&l.artist), norm_key(&l.title), norm_key(&l.album));
        let idx = *keys.entry(key).or_insert_with(|| {
            remote.push(RemoteTrack {
                title: l.title.clone(),
                artist: l.artist.clone(),
                album: l.album.clone(),
                duration_s: (l.dur > 0).then(|| f64::from(l.dur) / 1000.0),
                video_id: None,
            });
            remote.len() - 1
        });
        slot.push(Some(idx));
    }
    let hits = match_remote_tracks_many(&remote, local);
    let mut linked = 0;
    for (l, s) in listens.iter_mut().zip(slot) {
        if let Some(id) = s.and_then(|i| hits[i].as_ref()) {
            l.id = Some(id.clone());
            linked += 1;
        }
    }
    linked
}

fn write_export(listens: &ListenStore, dest: &Path, csv: bool) -> Result<usize, String> {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "listens".to_owned());
    let tmp = dest.with_file_name(format!(".{name}.tmp"));
    let res = (|| -> std::io::Result<usize> {
        let mut w = BufWriter::new(std::fs::File::create(&tmp)?);
        let n = if csv {
            import::export_csv(listens.iter(), &mut w)?
        } else {
            import::export_jsonl(listens.iter(), &mut w)?
        };
        w.flush()?;
        drop(w);
        std::fs::rename(&tmp, dest)?;
        Ok(n)
    })();
    res.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

impl Coordinator {
    /// Remembers the track whose listen is being tracked (start = wall clock minus position).
    pub(super) fn begin_listen(&mut self, track: &PlayableTrack, pos_s: f64) {
        let start = now_ms() - (pos_s.max(0.0) * 1000.0) as i64;
        let linked = track.local_id().map(str::to_owned);
        self.listen_current = Some((track.clone(), start, linked));
        if track.is_ytm() {
            self.spawn_ytm_listen_link(track, start);
        }
    }

    /// Records the listen of the track that is about to be replaced, if its play was counted.
    /// Must run before every `play_tracker.reset`/`reset_at`.
    pub(super) fn finalize_listen(&mut self) {
        let Some((id, heard)) = self.play_tracker.take_finished() else {
            return;
        };
        let Some((track, start, linked_id)) = self.listen_current.take() else {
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
            && let Some(art_id) = listen_art_cache::listen_art_id(
                &listen.artist,
                &listen.album,
                &listen.title,
            )
            && listen_art_cache::resolve_listen_art_path(&art_id).is_none()
        {
            let src_path = CoverPaths::ytm_art_path(vid);
            tokio::task::spawn_blocking(move || {
                if let Ok(bytes) = std::fs::read(&src_path) {
                    let _ = listen_art_cache::save_listen_art(&art_id, &bytes);
                }
            });
        }
        if !self.listens_loaded {
            // The history is still loading: keep the listen in memory and write it once the
            // loaded store is in place (appending first would be double-counted by the load).
            self.listens_pending.push(listen);
            return;
        }
        let _ = self.listen_tx.send(ListenWriterMsg::Append(listen.clone()));
        if let Some(buf) = self.import_buffer.as_mut() {
            // An import is merging a snapshot off-thread: touching the shared store now would
            // clone all of it on the coordinator. The listen joins the store when it returns.
            buf.push(listen);
            return;
        }
        Arc::make_mut(&mut self.listens).push_local(listen);
        self.emit_listens_changed();
        self.check_recap_due();
    }

    pub(super) fn emit_listens_changed(&self) {
        let _ = self.ui_tx.send(ControllerEvent::ListensChanged {
            version: self.listens.version(),
            count: self.listens.len(),
        });
    }

    pub(super) async fn flush_listens(&mut self) {
        // Quitting before the history loaded: the buffered listens still reach disk (append-only).
        for l in std::mem::take(&mut self.listens_pending) {
            let _ = self.listen_tx.send(ListenWriterMsg::Append(l));
        }
        let (done_tx, done_rx) = oneshot::channel();
        if self.listen_tx.send(ListenWriterMsg::Flush(done_tx)).is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(2), done_rx).await;
        }
    }

    /// Offers a monthly/yearly recap when one is due and the settings allow it.
    /// The same period is announced once (the UI keeps it and retries opening it itself).
    pub(super) fn check_recap_due(&mut self) {
        if !self.listens_loaded || !(self.settings.listening_stats && self.settings.recap_popups) {
            return;
        }
        if let Some(period) = recap::recap_due(
            &self.listens,
            now_ms(),
            &self.settings.recap_seen_month,
            self.settings.recap_seen_year,
        ) && self.last_due_emitted != Some(period)
        {
            self.last_due_emitted = Some(period);
            let _ = self.ui_tx.send(ControllerEvent::RecapDue(period));
        }
    }

    /// Startup: `AZUROSE_RECAP` forces a recap, otherwise the normal due check runs.
    pub(super) fn check_recap_at_startup(&mut self) {
        if let Ok(spec) = std::env::var("AZUROSE_RECAP") {
            match dev_recap_period(&spec, now_ms()) {
                Some(period) => {
                    info!(?period, "AZUROSE_RECAP forces a recap");
                    let _ = self.ui_tx.send(ControllerEvent::RecapDue(period));
                    return;
                }
                None => warn!(spec, "Ignoring unrecognised AZUROSE_RECAP value"),
            }
        }
        self.check_recap_due();
    }

    pub(super) fn compute_recap(&self, request: u64, period: RecapPeriod) {
        let store = Arc::clone(&self.listens);
        let ui_tx = self.ui_tx.clone();
        tokio::task::spawn_blocking(move || {
            let summary = Arc::new(recap::summarize(&store, period, now_ms()));
            let _ = ui_tx.send(ControllerEvent::RecapReady {
                request,
                period,
                summary,
            });
        });
    }

    /// Runs a history command, or parks it until the history has loaded.
    pub(super) fn route_listen_command(&mut self, cmd: ControllerCommand) {
        if !self.listens_loaded {
            self.listens_deferred.push(cmd);
            return;
        }
        self.run_listen_command(cmd);
    }

    fn run_listen_command(&mut self, cmd: ControllerCommand) {
        match cmd {
            ControllerCommand::ComputeRecap { request, period } => {
                self.compute_recap(request, period);
            }
            ControllerCommand::ImportListens { paths } => self.start_import_listens(paths),
            ControllerCommand::ExportListens { dest, csv } => self.export_listens(dest, csv),
            ControllerCommand::ClearListens { source } => self.clear_listens(source),
            _ => {}
        }
    }

    /// The history finished loading: install it, apply what happened meanwhile, run parked
    /// commands and do the startup recap check.
    pub(super) fn handle_listens_loaded(&mut self, store: ListenStore) {
        if self.listens_loaded {
            return;
        }
        self.listens = Arc::new(store);
        self.listens_loaded = true;
        let store = Arc::make_mut(&mut self.listens);
        for l in std::mem::take(&mut self.listens_pending) {
            store.push_local(l.clone());
            let _ = self.listen_tx.send(ListenWriterMsg::Append(l));
        }
        self.emit_listens_changed();
        for cmd in std::mem::take(&mut self.listens_deferred) {
            self.run_listen_command(cmd);
        }
        self.check_recap_at_startup();
    }

    pub(super) fn start_import_listens(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.import_buffer.is_some() {
            self.notice(
                NoticeKind::Warn,
                "Listens import busy · another import is running".to_owned(),
            );
            return;
        }
        self.import_buffer = Some(Vec::new());
        let local: Vec<LocalTrackRef> = self
            .albums
            .iter()
            .flat_map(|a| {
                a.tracks.iter().map(|t| LocalTrackRef {
                    id: t.id.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    duration_s: t.duration,
                })
            })
            .collect();
        let snapshot = Arc::clone(&self.listens);
        let epoch = self.listens_epoch;
        let done_tx = self.listen_import_done_tx.clone();
        tokio::task::spawn_blocking(move || {
            let (files, mut listens) = parse_files(&paths);
            let matched = link_to_library(&mut listens, &local);
            let mut merged = ListenStore::clone(&snapshot);
            drop(snapshot);
            let report = merged.merge(listens);
            let _ = done_tx.send(ListenImportDone {
                files,
                merged,
                report,
                matched,
                epoch,
            });
        });
    }

    /// Moves the listens that landed during an import into the live store.
    fn drain_import_buffer(&mut self) -> Vec<i32> {
        let buffered = self
            .import_buffer
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        if buffered.is_empty() {
            return Vec::new();
        }
        let store = Arc::make_mut(&mut self.listens);
        buffered.into_iter().map(|l| store.push_local(l)).collect()
    }

    pub(super) fn handle_listen_import_done(&mut self, done: ListenImportDone) {
        let ListenImportDone {
            files,
            merged,
            report,
            matched,
            epoch,
        } = done;
        let failed = files.iter().filter(|f| f.error.is_some()).count();
        // Taken on every completion path, so a later import is never refused as "busy".
        let buffered = self.import_buffer.take().unwrap_or_default();
        if epoch != self.listens_epoch {
            // The history was cleared while the import ran: do not bring it back.
            self.notice(
                NoticeKind::Warn,
                "Listens import discarded · history was cleared during the import".to_owned(),
            );
            let _ = self.ui_tx.send(ControllerEvent::ListenImportDone {
                files,
                added: 0,
                duplicates: 0,
                matched: 0,
            });
            // Listens finished during the import are already on disk (appended when they
            // ended): replay them into the live store so a later year save keeps them.
            if !buffered.is_empty() {
                let store = Arc::make_mut(&mut self.listens);
                for l in buffered {
                    store.push_local(l);
                }
                self.emit_listens_changed();
                self.check_recap_due();
            }
            return;
        }
        let mut store = merged;
        let mut years = report.years.clone();
        years.extend(buffered.into_iter().map(|l| store.push_local(l)));
        years.sort_unstable();
        years.dedup();
        self.listens = Arc::new(store);
        if !years.is_empty() {
            let _ = self
                .listen_tx
                .send(ListenWriterMsg::SaveYears(Arc::clone(&self.listens), years));
        }
        self.emit_listens_changed();
        let (kind, text) = if report.added == 0 && failed == files.len() {
            (
                NoticeKind::Error,
                "Listens import failed · no file could be read".to_owned(),
            )
        } else {
            (
                if failed > 0 {
                    NoticeKind::Warn
                } else {
                    NoticeKind::Success
                },
                format!(
                    "Listens imported · {} added, {} duplicates",
                    report.added, report.duplicates
                ),
            )
        };
        self.notice(kind, text);
        let _ = self.ui_tx.send(ControllerEvent::ListenImportDone {
            files,
            added: report.added,
            duplicates: report.duplicates,
            matched,
        });
        self.check_recap_due();
    }

    pub(super) fn export_listens(&self, dest: PathBuf, csv: bool) {
        let store = Arc::clone(&self.listens);
        let ui_tx = self.ui_tx.clone();
        tokio::task::spawn_blocking(move || {
            let (kind, text) = match write_export(&store, &dest, csv) {
                Ok(n) => (
                    NoticeKind::Success,
                    format!("Listens exported · {n} listens"),
                ),
                Err(e) => (NoticeKind::Error, format!("Export failed · {e}")),
            };
            let _ = ui_tx.send(ControllerEvent::Notice { kind, text });
        });
    }

    pub(super) fn clear_listens(&mut self, source: Option<ListenSource>) {
        // Whatever an in-flight import would bring back is stale after this.
        self.listens_epoch = self.listens_epoch.wrapping_add(1);
        self.last_due_emitted = None;
        let buffered_years = self.drain_import_buffer();
        match source {
            None => {
                Arc::make_mut(&mut self.listens).clear_memory();
                let _ = self.listen_tx.send(ListenWriterMsg::Clear);
            }
            Some(src) => {
                let mut years = Arc::make_mut(&mut self.listens).remove_source(src);
                years.extend(buffered_years);
                years.sort_unstable();
                years.dedup();
                if !years.is_empty() {
                    let _ = self
                        .listen_tx
                        .send(ListenWriterMsg::SaveYears(Arc::clone(&self.listens), years));
                }
            }
        }
        self.emit_listens_changed();
    }

    pub(super) fn mark_recap_seen(&mut self, period: RecapPeriod) {
        if !apply_recap_seen(&mut self.settings, period, now_ms()) {
            return;
        }
        self.save_settings_async();
        let _ = self.ui_tx.send(ControllerEvent::SettingsSaved(Box::new(
            self.settings.clone(),
        )));
        self.last_due_emitted = None;
        self.check_recap_due();
    }
}

/// Advances the seen-markers for a finished month/year; periods that have not ended yet (a
/// manual look at the current month) must not hide the real recap. Returns whether it changed.
fn apply_recap_seen(settings: &mut AppSettings, period: RecapPeriod, now: i64) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use azurose_core::listens::time::local_midnight_ms;

    #[test]
    fn dev_recap_spec_parsing() {
        let now = local_midnight_ms(2026, 1, 15);
        assert_eq!(
            dev_recap_period("month", now),
            Some(RecapPeriod::Month {
                year: 2025,
                month: 12
            })
        );
        assert_eq!(dev_recap_period("year", now), Some(RecapPeriod::Year(2025)));
        assert_eq!(dev_recap_period("2024", now), Some(RecapPeriod::Year(2024)));
        assert_eq!(
            dev_recap_period("2024-03", now),
            Some(RecapPeriod::Month {
                year: 2024,
                month: 3
            })
        );
        assert_eq!(dev_recap_period("2024-13", now), None);
        assert_eq!(dev_recap_period("nope", now), None);
    }

    #[test]
    fn recap_seen_ignores_unfinished_periods() {
        let now = local_midnight_ms(2026, 12, 6);
        let mut st = AppSettings::default();
        assert!(!apply_recap_seen(
            &mut st,
            RecapPeriod::Month {
                year: 2026,
                month: 12
            },
            now
        ));
        assert!(!apply_recap_seen(&mut st, RecapPeriod::Year(2026), now));
        assert!(st.recap_seen_month < month_key(2026, 12));
        assert!(apply_recap_seen(
            &mut st,
            RecapPeriod::Month {
                year: 2026,
                month: 11
            },
            now
        ));
        assert_eq!(st.recap_seen_month, month_key(2026, 11));
        assert!(!apply_recap_seen(
            &mut st,
            RecapPeriod::Month {
                year: 2026,
                month: 10
            },
            now
        ));
        assert!(apply_recap_seen(&mut st, RecapPeriod::Year(2025), now));
        assert_eq!(st.recap_seen_year, 2025);
    }

    #[test]
    fn links_listens_to_library_many_to_one() {
        let local = vec![LocalTrackRef {
            id: "/m/song.flac".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            duration_s: 200.0,
        }];
        let mk = |ts, title: &str| Listen {
            ts,
            title: title.into(),
            artist: "Artist".into(),
            ..Default::default()
        };
        let mut v = vec![mk(1, "Song"), mk(2, "Song"), mk(3, "Else")];
        assert_eq!(link_to_library(&mut v, &local), 2);
        assert_eq!(v[0].id.as_deref(), Some("/m/song.flac"));
        assert_eq!(v[1].id.as_deref(), Some("/m/song.flac"));
        assert!(v[2].id.is_none());
    }
}
